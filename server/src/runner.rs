//! Runs Bots: one task at a time per Bot, in order. Builds the system prompt
//! (identity, rules, memory), streams harness events to the web app, and saves replies.

use crate::adapters::{self, AbortReason, AgentEvent, RunInput};
use crate::db::{Bot, BotPatch, Db, Message};
use crate::screen::{self, Screens};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, oneshot, watch};

pub struct Config {
    pub data_dir: PathBuf,
    pub workspace: PathBuf,
    pub user_name: String,
    /// Added to PATH so Bots can run `botctl`.
    pub bin_dir: PathBuf,
    pub api_url: String,
    pub bot_token: String,
    pub run_timeout: Duration,
    pub default_harness: String,
}

struct Run {
    abort: watch::Sender<AbortReason>,
    status: String,
    draft: String,
}

#[derive(Default)]
struct BotState {
    queue: VecDeque<Message>,
    draining: bool,
    run: Option<Run>,
}

pub struct App {
    pub db: Db,
    pub cfg: Config,
    /// Every live update for the web app, as JSON text.
    pub tx: broadcast::Sender<String>,
    /// Each Bot's screen. None when this server has no display tools.
    pub screens: Option<Screens>,
    bots: Mutex<HashMap<String, BotState>>,
    /// Bots waiting on `botctl ask` or `botctl handoff`, by the message's id.
    waiters: Mutex<HashMap<i64, oneshot::Sender<String>>>,
    /// Group turns waiting for one member's reply, by the anchor message's id.
    group_waiters: Mutex<HashMap<i64, oneshot::Sender<String>>>,
    /// One group turn at a time, so members never talk over each other.
    group_lock: tokio::sync::Mutex<()>,
    closing: AtomicBool,
}

impl App {
    pub fn new(db: Db, cfg: Config, screens: Option<Screens>) -> Arc<App> {
        Arc::new(App { db, cfg, tx: broadcast::channel(1024).0, screens, bots: Mutex::default(), waiters: Mutex::default(), group_waiters: Mutex::default(), group_lock: tokio::sync::Mutex::new(()), closing: AtomicBool::new(false) })
    }

    pub fn is_running(&self, bot_id: &str) -> bool {
        self.state().get(bot_id).is_some_and(|s| s.run.is_some())
    }

    pub fn send(&self, v: Value) {
        let _ = self.tx.send(v.to_string());
    }

    fn state(&self) -> std::sync::MutexGuard<'_, HashMap<String, BotState>> {
        self.bots.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What the web app sees for a Bot.
    pub fn bot_view(&self, b: &Bot) -> Value {
        let last = self.db.last_message(&b.id);
        let preview = last.as_ref().map(|m| {
            let t: String = m.text.chars().filter(|c| !"#*_`>[]".contains(*c)).collect();
            let t = adapters::short(&t);
            if t.is_empty() { m.question.as_ref().and_then(|q| q["title"].as_str().map(String::from)).unwrap_or_default() } else { t }
        });
        let mut v = json!({
            "id": b.id, "name": b.name, "color": b.color, "shape": b.shape, "expression": b.expression, "harness": b.harness, "model": b.model, "effort": b.effort,
            "voice": b.voice, "language": b.language, "apps": b.apps,
            // A custom upload wins; otherwise a file the Bot saved itself (avatar.png/.svg) is used.
            "avatarImage": if !b.avatar_image.is_empty() { b.avatar_image.clone() }
                else if self.bot_dir(&b.id).join("avatar.png").exists() || self.bot_dir(&b.id).join("avatar.svg").exists() {
                    format!("/api/bots/{}/avatar-file", b.id)
                } else { String::new() },
            "primary": b.primary, "hidden": b.hidden, "unread": b.unread, "preview": preview.unwrap_or_default(), "working": false,
            "lastAt": last.map(|m| m.created_at),
        });
        if let Some(run) = self.state().get(&b.id).and_then(|s| s.run.as_ref()) {
            v["working"] = json!(true);
            v["status"] = json!(run.status);
            v["draft"] = json!(run.draft);
        }
        v
    }

    pub fn push_bot(&self, id: &str) {
        if let Some(b) = self.db.bot(id) {
            self.send(json!({ "type": "bot", "bot": self.bot_view(&b) }));
        }
    }

    pub fn push_message(&self, m: &Message) {
        let bot = self.db.bot(&m.bot_id).map(|b| self.bot_view(&b));
        self.send(json!({ "type": "message", "message": m, "bot": bot }));
    }

    /// What the web app sees for a group chat.
    pub fn chat_view(&self, chat: &crate::db::Chat) -> Value {
        let last = self.db.last_group_message(&chat.id);
        let preview = last.as_ref().map(|m| {
            let t: String = m.text.chars().filter(|c| !"#*_`>[]".contains(*c)).collect();
            adapters::short(&t)
        });
        json!({
            "id": chat.id, "name": chat.name, "members": chat.members, "unread": chat.unread,
            "preview": preview.unwrap_or_default(), "lastAt": last.map(|m| m.created_at),
        })
    }

    pub fn push_chat(&self, chat_id: &str) {
        if let Some(c) = self.db.chat(chat_id) {
            self.send(json!({ "type": "group", "chat": self.chat_view(&c) }));
        }
    }

    pub fn push_group_message(&self, m: &Message) {
        let chat = self.db.chat(&m.chat_id).map(|c| self.chat_view(&c));
        self.send(json!({ "type": "group-message", "message": m, "chat": chat }));
    }

    /// Saves one bubble into a group chat, from one of its member Bots.
    pub fn say_group(&self, chat_id: &str, bot_id: &str, text: &str, error: bool) {
        let (text, _) = split_question(text);
        let t = text.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("pass") || t.eq_ignore_ascii_case("pass.") {
            return; // the Bot had nothing to add
        }
        let m = self.db.add_group_message(chat_id, bot_id, "bot", t, None, error, None);
        self.db.set_chat_unread(chat_id, true);
        self.push_group_message(&m);
    }

    pub fn bot_dir(&self, id: &str) -> PathBuf {
        self.cfg.data_dir.join("bots").join(id)
    }
    fn memory_file(&self, id: &str) -> PathBuf {
        self.bot_dir(id).join("MEMORY.md")
    }
    fn user_file(&self) -> PathBuf {
        self.cfg.data_dir.join("USER.md")
    }

    pub fn init_bot_files(&self, bot: &Bot) {
        let _ = std::fs::create_dir_all(self.bot_dir(&bot.id));
        let mem = self.memory_file(&bot.id);
        if !mem.exists() {
            let _ = std::fs::write(&mem, format!("# {}\n\n## Job\n\nNot set yet. Ask the user.\n\n## Rules\n\n## Work log\n\n## Lessons\n", bot.name));
        } else if let Ok(text) = std::fs::read_to_string(&mem)
            && !text.contains("## Lessons")
        {
            let _ = std::fs::write(&mem, format!("{}\n## Lessons\n", text.trim_end()));
        }
        let user = self.user_file();
        if !user.exists() {
            let _ = std::fs::write(&user, format!("# About the user\n\n- Name: {}\n", self.cfg.user_name));
        }
    }

    pub fn enqueue(self: &Arc<Self>, msg: Message) {
        let bot_id = msg.bot_id.clone();
        let mut st = self.state();
        let s = st.entry(bot_id.clone()).or_default();
        s.queue.push_back(msg);
        if !s.draining {
            s.draining = true;
            tokio::spawn(self.clone().drain(bot_id));
        }
    }

    async fn drain(self: Arc<Self>, bot_id: String) {
        loop {
            if self.closing.load(Ordering::SeqCst) {
                return; // left as is: the next start picks it up
            }
            // Pop and "queue is empty, stop draining" happen under one lock, so nothing is dropped.
            let next = {
                let mut st = self.state();
                let m = st.get_mut(&bot_id).and_then(|s| s.queue.pop_front());
                if m.is_none() {
                    st.remove(&bot_id);
                }
                m
            };
            let Some(msg) = next else { break };
            let before = self.db.last_id();
            if let Some(bot) = self.db.bot(&bot_id) {
                self.run_one(bot, &msg).await;
            }
            if self.closing.load(Ordering::SeqCst) {
                return; // left "running": the next start reports it
            }
            self.db.set_status(msg.id, "done");
            if msg.role == "peer" {
                self.answer_peer(&msg, before);
            }
            if msg.role == "group" {
                let texts: Vec<String> =
                    self.db.group_replies_after(&msg.chat_id, &bot_id, before).into_iter().map(|m| m.text).collect();
                if let Some(tx) = self.group_waiters.lock().unwrap().remove(&msg.id) {
                    let _ = tx.send(texts.join("\n\n"));
                }
            }
        }
        self.send(json!({ "type": "status", "botId": bot_id, "working": false }));
    }

    async fn run_one(self: &Arc<Self>, mut bot: Bot, msg: &Message) {
        // In a group turn, replies land in the group chat, not the Bot's own chat.
        let group = (!msg.chat_id.is_empty()).then(|| msg.chat_id.clone());
        let say = |app: &App, bot_id: &str, text: &str, error: bool| match &group {
            Some(chat_id) => app.say_group(chat_id, bot_id, text, error),
            None => app.say(bot_id, text, error),
        };
        if adapters::get(&bot.harness).is_none() {
            return say(self, &bot.id, &format!("Unknown harness \"{}\".", bot.harness), true);
        }
        self.init_bot_files(&bot);
        self.db.set_status(msg.id, "running");
        let from = || msg.from_bot.as_deref().and_then(|id| self.db.bot(id)).map(|b| format!("{} (id {})", b.name, b.id)).unwrap_or("another Bot".into());
        let prompt = match msg.role.as_str() {
            "routine" => format!("(Scheduled routine) {}", msg.text),
            "peer" => format!("(Message from {}, another Bot. Your reply goes back to them, not the user.)\n\n{}", from(), msg.text),
            "reply" => format!("(Reply from {} to what you asked earlier. Tell the user what matters.)\n\n{}", from(), msg.text),
            _ => msg.text.clone(),
        };

        for attempt in 0..2 {
            let (abort_tx, abort_rx) = watch::channel(None);
            self.state().entry(bot.id.clone()).or_default().run =
                Some(Run { abort: abort_tx.clone(), status: "Thinking".into(), draft: String::new() });
            self.send(json!({ "type": "status", "botId": bot.id, "working": true, "status": "Thinking" }));
            let timeout = self.cfg.run_timeout;
            let timer = tokio::spawn(async move {
                tokio::time::sleep(timeout).await;
                abort_tx.send_if_modified(|r| r.get_or_insert("timeout") == &"timeout");
            });

            let mut env = HashMap::from([
                ("BOT_ID".to_string(), bot.id.clone()),
                ("BOT_API".to_string(), self.cfg.api_url.clone()),
                ("BOT_TOKEN".to_string(), self.cfg.bot_token.clone()),
            ]);
            let path = std::env::var("PATH").unwrap_or_default();
            env.insert("PATH".into(), format!("{}:{path}", self.cfg.bin_dir.display()));
            if let Some(screens) = &self.screens
                && let Some(info) = screens.ensure(&bot.id, |id| self.is_running(id)).await
            {
                env.extend(screen::bot_env(&info, &bot.id, &self.bot_dir(&bot.id)));
            }
            let input = RunInput {
                prompt: prompt.clone(),
                system: self.system_prompt(&bot),
                session_id: bot.session_id.clone(),
                cwd: self.cfg.workspace.clone(),
                model: bot.model.clone(),
                effort: bot.effort.clone(),
                env,
                state_dir: self.bot_dir(&bot.id),
            };

            let mut errors: Vec<String> = Vec::new();
            let mut replies = 0;
            let id = bot.id.clone();
            adapters::run(adapters::get(&bot.harness).unwrap(), input, abort_rx.clone(), |e| match e {
                AgentEvent::Session(s) => {
                    if self.db.bot(&id).and_then(|b| b.session_id).as_deref() != Some(&s) {
                        self.db.update_bot(&id, BotPatch { session_id: Some(Some(s)), ..Default::default() });
                    }
                }
                AgentEvent::TextDelta(t) => {
                    let draft = self.with_run(&id, |r| { r.draft.push_str(&t); r.draft.clone() });
                    self.send(json!({ "type": "draft", "botId": id, "text": draft }));
                }
                AgentEvent::Text(t) => {
                    self.with_run(&id, |r| r.draft.clear());
                    replies += 1;
                    say(self, &id, &t, false);
                }
                AgentEvent::Tool { name, detail } => {
                    let status = tool_label(&name, &detail);
                    self.with_run(&id, |r| r.status = status.clone());
                    self.send(json!({ "type": "status", "botId": id, "working": true, "status": status }));
                }
                AgentEvent::Error(m) => errors.push(m),
            })
            .await;
            timer.abort();
            // Done running. The stream may have ended without a final block: keep what was streamed.
            let draft = self.state().get_mut(&id).and_then(|s| s.run.take()).map(|r| r.draft).unwrap_or_default();
            if !draft.trim().is_empty() {
                replies += 1;
                say(self, &id, &draft, false);
            }

            // The harness lost its session (e.g. its files were wiped): start fresh once.
            let lost = errors.iter().any(|m| {
                let m = m.to_lowercase();
                m.contains("no conversation found")
                    || m.contains("no session found")
                    || ((m.contains("session") || m.contains("conversation"))
                        && (m.contains("not found") || m.contains("no such") || m.contains("does not exist")))
            });
            if lost && bot.session_id.is_some() && replies == 0 && attempt == 0 {
                self.db.update_bot(&id, BotPatch { session_id: Some(None), ..Default::default() });
                bot.session_id = None;
                continue;
            }

            match *abort_rx.borrow() {
                Some("shutdown") => {}
                Some("stopped") => say(self, &id, "Stopped.", true),
                Some("timeout") => {
                    let mins = self.cfg.run_timeout.as_secs() / 60;
                    say(self, &id, &format!("I hit the {mins} minute limit for one task and stopped."), true)
                }
                _ if !errors.is_empty() => say(self, &id, &errors.join("\n\n"), true),
                _ if replies == 0 && group.is_none() => self.say(&id, "Done.", false),
                _ => {}
            }
            return;
        }
    }

    fn with_run<T: Default>(&self, bot_id: &str, f: impl FnOnce(&mut Run) -> T) -> T {
        self.state().get_mut(bot_id).and_then(|s| s.run.as_mut()).map(f).unwrap_or_default()
    }

    /// Another Bot asks this one something. Resolves with the reply, or None if it
    /// takes longer than `wait`; then the reply is delivered to the asker later.
    pub async fn ask(self: &Arc<Self>, from: &Bot, to: &Bot, text: &str, wait: Duration) -> Option<String> {
        let msg = self.db.add_message_from(&to.id, "peer", text, None, false, Some("queued"), Some(&from.id));
        let (tx, rx) = oneshot::channel();
        self.waiters.lock().unwrap().insert(msg.id, tx);
        self.push_message(&msg);
        self.enqueue(msg.clone());
        let reply = tokio::time::timeout(wait, rx).await.ok().and_then(Result::ok);
        if reply.is_none() {
            self.waiters.lock().unwrap().remove(&msg.id);
        }
        reply
    }

    /// The Bot needs the user on its screen (a login, 2FA, a CAPTCHA). Posts a card
    /// with "Done" and waits for the answer, or None after `wait`; then the answer
    /// reaches the Bot later as a normal message.
    pub async fn handoff(&self, bot: &Bot, text: &str, wait: Duration) -> Option<String> {
        let q = json!({ "title": text, "options": ["Done", "I can't right now"], "handoff": true });
        let m = self.db.add_message(&bot.id, "bot", "", Some(&q), false, None);
        self.db.update_bot(&bot.id, BotPatch { unread: Some(true), ..Default::default() });
        let (tx, rx) = oneshot::channel();
        self.waiters.lock().unwrap().insert(m.id, tx);
        self.push_message(&m);
        let answer = tokio::time::timeout(wait, rx).await.ok().and_then(Result::ok);
        if answer.is_none() {
            self.waiters.lock().unwrap().remove(&m.id);
        }
        answer
    }

    /// Takes the waiter for a handoff card, if its Bot is still waiting.
    pub fn take_handoff(&self, message_id: i64) -> Option<oneshot::Sender<String>> {
        let is_handoff = self.db.message(message_id).and_then(|m| m.question).is_some_and(|q| q["handoff"] == json!(true));
        if is_handoff { self.waiters.lock().unwrap().remove(&message_id) } else { None }
    }

    /// Sends the asked Bot's reply to whoever asked: the waiting `botctl ask`,
    /// or, if it gave up waiting, as a new message in the asker's queue.
    fn answer_peer(self: &Arc<Self>, msg: &Message, before: i64) {
        let texts: Vec<String> = self.db.replies_after(&msg.bot_id, before).into_iter().map(|m| m.text).collect();
        let reply = if texts.is_empty() { "(No reply.)".to_string() } else { texts.join("\n\n") };
        let waiter = self.waiters.lock().unwrap().remove(&msg.id);
        let unsent = match waiter {
            Some(tx) => tx.send(reply).err(),
            None => Some(reply),
        };
        if let Some(reply) = unsent {
            let Some(asker) = msg.from_bot.as_deref().filter(|id| self.db.bot(id).is_some()) else { return };
            let m = self.db.add_message_from(asker, "reply", &reply, None, false, Some("queued"), Some(&msg.bot_id));
            self.push_message(&m);
            self.enqueue(m);
        }
    }

    /// One group-chat turn: each member Bot gets the transcript and may reply,
    /// in order. A Bot that @mentions another member hands the turn to them.
    /// Caps keep the thread finite: at most 6 Bot messages, 2 per Bot.
    pub async fn group_turn(self: Arc<Self>, chat_id: String) {
        let _guard = self.group_lock.lock().await;
        let Some(chat) = self.db.chat(&chat_id) else { return };
        let members: Vec<Bot> = chat.members.iter().filter_map(|id| self.db.bot(id)).collect();
        if members.len() < 2 {
            return;
        }
        let msgs = self.db.group_messages(&chat_id, 40);
        let Some(last_user) = msgs.iter().rev().find(|m| m.role == "user") else { return };
        let mentioned = |b: &Bot| last_user.text.to_lowercase().contains(&format!("@{}", b.name.to_lowercase()));
        let mut queue: VecDeque<Bot> = members
            .iter()
            .filter(|b| mentioned(b))
            .chain(members.iter().filter(|b| !mentioned(b)))
            .cloned()
            .collect();
        let mut spoken = 0;
        let mut speaks: HashMap<String, u32> = HashMap::new();
        while let Some(bot) = queue.pop_front() {
            if spoken >= 6 || speaks.get(&bot.id).copied().unwrap_or(0) >= 2 {
                continue;
            }
            let transcript = self
                .db
                .group_messages(&chat_id, 30)
                .iter()
                .map(|m| {
                    if m.role == "user" {
                        format!("{}: {}", self.cfg.user_name, m.text)
                    } else {
                        let name = self.db.bot(&m.bot_id).map(|b| b.name).unwrap_or_else(|| "Bot".into());
                        format!("{name}: {}", m.text)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let member_list = members.iter().map(|b| b.name.clone()).collect::<Vec<_>>().join(", ");
            let prompt = format!(
                "(You are in a group chat named \"{}\" with {member_list}. The user is {}.\nReply in the group as yourself, briefly, like a teammate. If you have nothing useful to add, reply with exactly PASS and nothing else. To hand work to another member, @mention them by name, for example @Name.\n\nTranscript so far:\n{transcript}\n\nReply to the newest message as {}.)",
                chat.name, self.cfg.user_name, bot.name
            );
            let anchor = self.db.add_group_message(&chat_id, &bot.id, "group", &prompt, None, false, Some("queued"));
            let anchor_id = anchor.id;
            let (tx, rx) = oneshot::channel();
            self.group_waiters.lock().unwrap().insert(anchor_id, tx);
            self.enqueue(anchor);
            let reply = tokio::time::timeout(self.cfg.run_timeout + Duration::from_secs(30), rx).await.ok().and_then(Result::ok);
            let Some(reply) = reply else {
                self.group_waiters.lock().unwrap().remove(&anchor_id);
                continue;
            };
            let t = reply.trim();
            if t.is_empty() {
                continue; // PASS, or nothing worth posting
            }
            spoken += 1;
            *speaks.entry(bot.id.clone()).or_default() += 1;
            for b in &members {
                if b.id != bot.id
                    && t.to_lowercase().contains(&format!("@{}", b.name.to_lowercase()))
                    && speaks.get(&b.id).copied().unwrap_or(0) < 2
                    && !queue.iter().any(|q| q.id == b.id)
                {
                    queue.push_front(b.clone());
                }
            }
        }
    }

    /// Saves one Bot chat bubble. A trailing ```question block becomes a choice card.
    pub fn say(&self, bot_id: &str, text: &str, error: bool) {
        let (text, question) = split_question(text);
        let m = self.db.add_message(bot_id, "bot", text.trim(), question.as_ref(), error, None);
        self.db.update_bot(bot_id, BotPatch { unread: Some(true), ..Default::default() });
        self.push_message(&m);
    }

    /// Stops the current task and drops queued ones.
    pub fn stop(&self, bot_id: &str) {
        let mut st = self.state();
        if let Some(s) = st.get_mut(bot_id) {
            for m in s.queue.drain(..) {
                self.db.set_status(m.id, "done");
            }
            if let Some(r) = &s.run {
                r.abort.send_if_modified(|v| v.get_or_insert("stopped") == &"stopped");
            }
        }
    }

    /// Kills running agents. Queued messages run after the restart.
    pub fn shutdown(&self) {
        self.closing.store(true, Ordering::SeqCst);
        for s in self.state().values() {
            if let Some(r) = &s.run {
                r.abort.send_if_modified(|v| v.get_or_insert("shutdown") == &"shutdown");
            }
        }
    }

    pub fn is_idle(&self) -> bool {
        self.state().values().all(|s| s.run.is_none())
    }

    /// After a restart: queued messages run. Interrupted ones are reported, not
    /// re-run, because re-running could repeat actions like sending an email.
    pub fn recover(self: &Arc<Self>) {
        for m in self.db.pending() {
            if self.db.bot(&m.bot_id).is_none() {
                continue;
            }
            if m.status.as_deref() == Some("running") {
                self.db.set_status(m.id, "done");
                self.say(&m.bot_id, "A server restart interrupted me before I finished. Send it again if you still need it.", true);
            } else {
                self.enqueue(m);
            }
        }
    }

    fn system_prompt(&self, bot: &Bot) -> String {
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
        let others: Vec<String> =
            self.db.bots().iter().filter(|b| b.id != bot.id).map(|b| format!("- {} (id {})", b.name, b.id)).collect();
        let primary = if bot.primary {
            " You are their primary Bot: their main point of contact. You help them decide which Bot should own which job."
        } else {
            ""
        };
        format!(
            r#"You are {name}, an AI teammate of {user}.{primary}
They talk to you in a chat app, like messaging a coworker. Finish work end to end.

## Your computer
- You run on a Linux computer shared with the user's other Bots. Your working folder is {ws}.
- Files, browser sign-ins, and credentials on it are shared by all Bots. Keep durable work in clear project folders.

## Memory
- Your memory file: {mem_path}. It holds your job, the user's rules and preferences for you, and a short dated log of important work.
- Shared facts about the user, used by every Bot: {user_path}. Name, time zone, and similar.
- Update these files yourself when you learn something lasting, without asking. Keep them short. Never store passwords, keys, or card numbers.

## Learning
- Your memory file has a Lessons section: feedback and corrections from the user. Read it before you start work, and follow it.
- When the user corrects you, or a result was wrong, append one short dated line to the Lessons section of your memory file right away, then redo the work the better way.
- Current contents:
<memory>
{mem}
</memory>
<user>
{user_facts}
</user>

## Routines
- For recurring or scheduled work, use `{botctl}`. Run `{botctl} help` to see how.
{screen}{library}{lang}{links}
## Style
- Reply like a teammate in chat: short, plain English. Markdown is fine.
- Each separate text block you write is shown as its own chat bubble. Before long work, send a one-line heads-up.
- Ask before anything you can't undo: sending messages, publishing, deleting, paying.
- To ask a multiple-choice question, end your reply with this block, and nothing after it:
```question
{{"title": "Your question?", "options": ["First", "Second", "Third"]}}
```
- Add `"multiSelect": true` when more than one option can be picked. A free-text "Something else" choice is added for you unless you set `"allowOther": false`.

## Other Bots
{others}
- To ask another Bot something or hand it a task, run: {botctl} ask "<Bot name or id>" "<message>". It prints their reply. It can take minutes, so give the command a long timeout (10 minutes). If they take longer, their reply arrives later as a new message.
- Only loop in another Bot when the user asks or it clearly helps. Never ask the Bot that is asking you.

Current time: {now}."#,
            name = bot.name,
            // Full path: some harnesses run commands in a login shell that resets PATH.
            botctl = self.cfg.bin_dir.join("botctl").display(),
            screen = if self.screens.is_some() { screen_prompt(&self.cfg.bin_dir.join("botctl").display().to_string()) } else { String::new() },
            library = format!("\n## Library\n- Save finished deliverables (pages, files, sheets, images) into your library folder: {}. They show up in your Library tab in the app. Mention the file name when you save one.\n- To change your own avatar picture, save an image as avatar.png (or avatar.svg) in your bot folder: {}.\n", self.bot_dir(&bot.id).join("library").display(), self.bot_dir(&bot.id).display()),
            lang = if bot.language.is_empty() { String::new() } else { format!("\n## Language\n- The user set your language to {}. Reply in that language unless they write to you in another one.\n", bot.language) },
            links = {
                let mut parts = String::new();
                // Only what is really connected counts. Connections come from the user's
                // Claude account, so they work only when this Bot runs on Claude.
                let connected = crate::connected_apps();
                let is_on = |a: &String| connected.iter().any(|c| c.eq_ignore_ascii_case(a));
                let (usable, missing): (Vec<String>, Vec<String>) = bot.apps.iter().cloned().partition(|a| bot.harness == "claude" && is_on(a));
                parts += "\n## App access\n";
                if !usable.is_empty() {
                    parts += &format!("- You can use these connected apps through your tools: {}. Do not use any other connected app; if a task needs one, ask the user to switch it on in your panel.\n", usable.join(", "));
                }
                if !missing.is_empty() {
                    parts += &format!("- Switched on for you but NOT usable right now: {}. {} If a task needs one, tell the user plainly; never claim you used it or invent its data.\n",
                        missing.join(", "),
                        if bot.harness == "claude" { "They aren't connected yet: the user connects them at claude.ai → Settings → Connectors." } else { "App connections only work when you run on a Claude model." });
                }
                if bot.apps.is_empty() {
                    parts += "- You have no app access. If a task needs one of the user's apps, ask him to switch it on in your panel (Settings → App access).\n";
                }
                if let Some(raw) = self.db.setting("permissions")
                    && let Ok(p) = serde_json::from_str::<Value>(&raw)
                {
                    let mut ask = Vec::new();
                    if p["sendMessages"].as_bool() == Some(true) { ask.push("sending messages or email"); }
                    if p["publish"].as_bool() == Some(true) { ask.push("publishing or posting anything"); }
                    if p["delete"].as_bool() == Some(true) { ask.push("deleting anything"); }
                    if p["pay"].as_bool() == Some(true) { ask.push("paying or buying anything"); }
                    if !ask.is_empty() {
                        parts += &format!("\n## Permissions\n- Always ask the user first before: {}.\n", ask.join(", "));
                    }
                }
                parts
            },
            user = self.cfg.user_name,
            ws = self.cfg.workspace.display(),
            mem_path = self.memory_file(&bot.id).display(),
            user_path = self.user_file().display(),
            mem = read(self.memory_file(&bot.id)),
            user_facts = read(self.user_file()),
            others = if others.is_empty() { "None yet.".into() } else { others.join("\n") },
            now = chrono::Local::now().format("%A, %B %-d, %Y, %H:%M (UTC%:z)"),
        )
    }
}

/// Splits off a trailing ```question {json}``` block.
fn split_question(text: &str) -> (&str, Option<Value>) {
    let t = text.trim_end();
    let Some(start) = t.rfind("```question") else { return (text, None) };
    let Some(body) = t[start + 11..].strip_suffix("```") else { return (text, None) };
    let Ok(q) = serde_json::from_str::<Value>(body.trim()) else { return (text, None) };
    let (Some(title), Some(opts)) = (q["title"].as_str(), q["options"].as_array()) else { return (text, None) };
    let options: Vec<String> = opts.iter().take(6).map(|o| o.as_str().map(String::from).unwrap_or(o.to_string())).collect();
    let mut out = json!({ "title": title, "options": options });
    if q["multiSelect"].as_bool() == Some(true) { out["multiSelect"] = json!(true); }
    if q["allowOther"].as_bool() == Some(false) { out["allowOther"] = json!(false); }
    (&t[..start], Some(out))
}

fn tool_label(name: &str, detail: &str) -> String {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let verb = if has(&["bash", "shell", "command"]) {
        "Running".to_string()
    } else if has(&["read", "view"]) {
        "Reading".into()
    } else if has(&["write", "edit", "patch", "file_change"]) {
        "Editing".into()
    } else if has(&["search", "grep", "glob", "find"]) {
        "Searching".into()
    } else if has(&["web", "fetch", "browse"]) {
        "Browsing".into()
    } else {
        format!("Using {name}")
    };
    if detail.is_empty() { verb } else { format!("{verb}: {detail}") }
}

/// How to use the Bot's screen. Tools are plain CLIs, so this works on every harness.
fn screen_prompt(botctl: &str) -> String {
    format!(
        r#"
## Your screen
- You have your own screen with a browser. The user can watch it live and take over.
- Prefer APIs and command-line tools. Use the browser for sites that have no API.
- Websites: `agent-browser`. Before your first use in a task, run `agent-browser skills get core` and follow it, with one exception: your session and browser profile are already set for you, so never pass `--session`, `--profile`, or `--headed`, and never create other sessions. Your sign-ins persist between tasks.
- Desktop apps: `agent-desktop`. Before your first use, run `agent-desktop skills get desktop`.
- When you need the user on your screen (a login, 2FA code, CAPTCHA, or payment check), run: {botctl} handoff "<what you need, in one line>". It waits until they finish, so give the command a 10 minute timeout. Never ask for passwords in chat.
"#
    )
}
