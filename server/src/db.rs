//! SQLite storage: Bots, messages, routines. One connection behind a mutex;
//! every call is short.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use serde_json::Value;
use std::sync::Mutex;

#[derive(Clone, Serialize)]
pub struct Bot {
    pub id: String,
    pub name: String,
    pub color: String,
    pub shape: String,
    pub expression: String,
    pub voice: String,
    pub language: String,
    pub avatar_image: String,
    /// Muse-connected apps this Bot may use (app names).
    pub apps: Vec<String>,
    pub harness: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    #[serde(skip)]
    pub session_id: Option<String>,
    pub primary: bool,
    pub hidden: bool,
    pub unread: bool,
    pub created_at: i64,
}

#[derive(Clone, Serialize)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub members: Vec<String>,
    pub unread: bool,
    #[serde(rename = "createdAt")]
    pub created_at: i64,
}

#[derive(Clone, Serialize)]
pub struct Message {
    pub id: i64,
    #[serde(rename = "botId")]
    pub bot_id: String,
    /// Group chat id, or "" for a Bot's own chat.
    #[serde(rename = "chatId")]
    pub chat_id: String,
    /// "user", "bot", or "routine"
    pub role: String,
    pub text: String,
    /// { title, options, picked? }
    pub question: Option<Value>,
    pub error: bool,
    /// "queued" | "running" | "done" for user and routine messages
    #[serde(skip)]
    pub status: Option<String>,
    /// For "peer" and "reply" messages: the other Bot's id.
    #[serde(rename = "fromBot")]
    pub from_bot: Option<String>,
    /// Emoji reactions on this message: { "👍": 1 }.
    #[serde(default)]
    pub reactions: Value,
    #[serde(rename = "at")]
    pub created_at: i64,
}

#[derive(Clone, Serialize)]
pub struct Routine {
    pub id: String,
    pub bot_id: String,
    pub name: String,
    pub cron: String,
    pub instruction: String,
    pub enabled: bool,
    pub last_run_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Default)]
pub struct BotPatch {
    pub name: Option<String>,
    pub color: Option<String>,
    pub shape: Option<String>,
    pub expression: Option<String>,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub avatar_image: Option<String>,
    pub apps: Option<Vec<String>>,
    pub harness: Option<String>,
    pub model: Option<Option<String>>,
    pub effort: Option<Option<String>>,
    pub session_id: Option<Option<String>>,
    pub hidden: Option<bool>,
    pub unread: Option<bool>,
}

pub struct Db(Mutex<Connection>);

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn bot_row(r: &Row) -> rusqlite::Result<Bot> {
    let apps: String = r.get("apps")?;
    Ok(Bot {
        id: r.get("id")?,
        name: r.get("name")?,
        color: r.get("color")?,
        shape: r.get("shape")?,
        expression: r.get("expression")?,
        voice: r.get("voice")?,
        language: r.get("language")?,
        avatar_image: r.get("avatar_image")?,
        apps: serde_json::from_str(&apps).unwrap_or_default(),
        harness: r.get("harness")?,
        model: r.get("model")?,
        effort: r.get("effort")?,
        session_id: r.get("session_id")?,
        primary: r.get("primary_bot")?,
        hidden: r.get("hidden")?,
        unread: r.get("unread")?,
        created_at: r.get("created_at")?,
    })
}

fn message_row(r: &Row) -> rusqlite::Result<Message> {
    let q: Option<String> = r.get("question")?;
    let rx: Option<String> = r.get("reactions")?;
    Ok(Message {
        id: r.get("id")?,
        bot_id: r.get("bot_id")?,
        chat_id: r.get("chat_id")?,
        role: r.get("role")?,
        text: r.get("text")?,
        question: q.and_then(|s| serde_json::from_str(&s).ok()),
        error: r.get("error")?,
        status: r.get("status")?,
        from_bot: r.get("from_bot")?,
        reactions: rx.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| serde_json::json!({})),
        created_at: r.get("created_at")?,
    })
}

fn routine_row(r: &Row) -> rusqlite::Result<Routine> {
    Ok(Routine {
        id: r.get("id")?,
        bot_id: r.get("bot_id")?,
        name: r.get("name")?,
        cron: r.get("cron")?,
        instruction: r.get("instruction")?,
        enabled: r.get("enabled")?,
        last_run_at: r.get("last_run_at")?,
        created_at: r.get("created_at")?,
    })
}

impl Db {
    pub fn open(path: &std::path::Path) -> rusqlite::Result<Db> {
        let c = Connection::open(path)?;
        c.execute_batch(
            "PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS bots (
              id TEXT PRIMARY KEY,
              name TEXT NOT NULL,
              color TEXT NOT NULL,
              shape TEXT NOT NULL,
              harness TEXT NOT NULL,
              model TEXT,
              session_id TEXT,
              primary_bot INTEGER NOT NULL DEFAULT 0,
              hidden INTEGER NOT NULL DEFAULT 0,
              unread INTEGER NOT NULL DEFAULT 0,
              created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS messages (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              bot_id TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
              role TEXT NOT NULL,
              text TEXT NOT NULL,
              question TEXT,
              error INTEGER NOT NULL DEFAULT 0,
              status TEXT,
              created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS messages_bot ON messages(bot_id, id);
            CREATE TABLE IF NOT EXISTS routines (
              id TEXT PRIMARY KEY,
              bot_id TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
              name TEXT NOT NULL,
              cron TEXT NOT NULL,
              instruction TEXT NOT NULL,
              enabled INTEGER NOT NULL DEFAULT 1,
              last_run_at INTEGER,
              created_at INTEGER NOT NULL
            );",
        )?;
        // Added after the first release; fails harmlessly if it already exists.
        let _ = c.execute("ALTER TABLE messages ADD COLUMN from_bot TEXT", []);
        let _ = c.execute("ALTER TABLE bots ADD COLUMN effort TEXT", []);
        let _ = c.execute("ALTER TABLE bots ADD COLUMN expression TEXT NOT NULL DEFAULT 'neutral'", []);
        let _ = c.execute("ALTER TABLE bots ADD COLUMN voice TEXT NOT NULL DEFAULT ''", []);
        let _ = c.execute("ALTER TABLE bots ADD COLUMN language TEXT NOT NULL DEFAULT ''", []);
        let _ = c.execute("ALTER TABLE bots ADD COLUMN avatar_image TEXT NOT NULL DEFAULT ''", []);
        let _ = c.execute("ALTER TABLE messages ADD COLUMN reactions TEXT NOT NULL DEFAULT '{}'", []);
        let _ = c.execute("ALTER TABLE messages ADD COLUMN chat_id TEXT NOT NULL DEFAULT ''", []);
        let _ = c.execute("ALTER TABLE bots ADD COLUMN apps TEXT NOT NULL DEFAULT ''", []);
        let _ = c.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS vault_items (
               id INTEGER PRIMARY KEY AUTOINCREMENT, type TEXT NOT NULL, title TEXT NOT NULL,
               subtitle TEXT NOT NULL DEFAULT '', fields TEXT NOT NULL DEFAULT '{}',
               hints TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS chats (
               id TEXT PRIMARY KEY, name TEXT NOT NULL, unread INTEGER NOT NULL DEFAULT 0,
               created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS chat_members (
               chat_id TEXT NOT NULL, bot_id TEXT NOT NULL, PRIMARY KEY (chat_id, bot_id)
             );",
        );
        Ok(Db(Mutex::new(c)))
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    // Bots

    pub fn bots(&self) -> Vec<Bot> {
        let c = self.c();
        let mut s = c.prepare("SELECT * FROM bots ORDER BY primary_bot DESC, created_at").unwrap();
        s.query_map([], bot_row).unwrap().filter_map(Result::ok).collect()
    }

    pub fn bot(&self, id: &str) -> Option<Bot> {
        self.c().query_row("SELECT * FROM bots WHERE id = ?", [id], bot_row).optional().ok().flatten()
    }

    pub fn create_bot(&self, name: &str, color: &str, shape: &str, expression: &str, harness: &str, model: Option<&str>, primary: bool) -> Bot {
        let id = crate::short_id();
        self.c()
            .execute(
                "INSERT INTO bots (id, name, color, shape, expression, harness, model, primary_bot, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![id, name, color, shape, expression, harness, model, primary, now()],
            )
            .unwrap();
        self.bot(&id).unwrap()
    }

    pub fn update_bot(&self, id: &str, p: BotPatch) {
        let c = self.c();
        let set = |col: &str, v: &dyn rusqlite::ToSql| {
            c.execute(&format!("UPDATE bots SET {col} = ? WHERE id = ?"), params![v, id]).unwrap();
        };
        if let Some(v) = p.name { set("name", &v) }
        if let Some(v) = p.color { set("color", &v) }
        if let Some(v) = p.shape { set("shape", &v) }
        if let Some(v) = p.expression { set("expression", &v) }
        if let Some(v) = p.voice { set("voice", &v) }
        if let Some(v) = p.language { set("language", &v) }
        if let Some(v) = p.avatar_image { set("avatar_image", &v) }
        if let Some(v) = p.apps { set("apps", &serde_json::to_string(&v).unwrap_or_default()) }
        if let Some(v) = p.harness { set("harness", &v) }
        if let Some(v) = p.model { set("model", &v) }
        if let Some(v) = p.effort { set("effort", &v) }
        if let Some(v) = p.session_id { set("session_id", &v) }
        if let Some(v) = p.hidden { set("hidden", &v) }
        if let Some(v) = p.unread { set("unread", &v) }
    }

    pub fn delete_bot(&self, id: &str) {
        self.c().execute("DELETE FROM bots WHERE id = ?", [id]).unwrap();
    }

    // Messages

    pub fn messages(&self, bot_id: &str, limit: i64) -> Vec<Message> {
        let c = self.c();
        let mut s = c
            .prepare("SELECT * FROM (SELECT * FROM messages WHERE bot_id = ? AND chat_id = '' ORDER BY id DESC LIMIT ?) ORDER BY id")
            .unwrap();
        s.query_map(params![bot_id, limit], message_row).unwrap().filter_map(Result::ok).collect()
    }

    pub fn last_message(&self, bot_id: &str) -> Option<Message> {
        self.c()
            .query_row(
                "SELECT * FROM messages WHERE bot_id = ? AND chat_id = '' AND role NOT IN ('routine', 'system') ORDER BY id DESC LIMIT 1",
                [bot_id],
                message_row,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn message(&self, id: i64) -> Option<Message> {
        self.c().query_row("SELECT * FROM messages WHERE id = ?", [id], message_row).optional().ok().flatten()
    }

    pub fn add_message(&self, bot_id: &str, role: &str, text: &str, question: Option<&Value>, error: bool, status: Option<&str>) -> Message {
        self.add_message_from(bot_id, role, text, question, error, status, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_message_from(&self, bot_id: &str, role: &str, text: &str, question: Option<&Value>, error: bool, status: Option<&str>, from_bot: Option<&str>) -> Message {
        let c = self.c();
        c.execute(
            "INSERT INTO messages (bot_id, role, text, question, error, status, from_bot, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![bot_id, role, text, question.map(|q| q.to_string()), error, status, from_bot, now()],
        )
        .unwrap();
        let id = c.last_insert_rowid();
        drop(c);
        self.message(id).unwrap()
    }

    pub fn last_id(&self) -> i64 {
        self.c().query_row("SELECT COALESCE(MAX(id), 0) FROM messages", [], |r| r.get(0)).unwrap_or(0)
    }

    /// The Bot's chat bubbles written after message `after`.
    pub fn replies_after(&self, bot_id: &str, after: i64) -> Vec<Message> {
        let c = self.c();
        let mut s = c.prepare("SELECT * FROM messages WHERE bot_id = ? AND id > ? AND role = 'bot' AND chat_id = '' ORDER BY id").unwrap();
        s.query_map(params![bot_id, after], message_row).unwrap().filter_map(Result::ok).collect()
    }

    pub fn set_status(&self, id: i64, status: &str) {
        if id <= 0 {
            return; // synthetic group-turn anchor, not a stored row to track
        }
        self.c().execute("UPDATE messages SET status = ? WHERE id = ?", params![status, id]).unwrap();
    }

    pub fn set_question(&self, id: i64, q: &Value) {
        self.c().execute("UPDATE messages SET question = ? WHERE id = ?", params![q.to_string(), id]).unwrap();
    }

    pub fn pending(&self) -> Vec<Message> {
        let c = self.c();
        let mut s = c.prepare("SELECT * FROM messages WHERE status IN ('queued', 'running') AND chat_id = '' ORDER BY id").unwrap();
        s.query_map([], message_row).unwrap().filter_map(Result::ok).collect()
    }

    // Group chats

    fn chat_row(&self, c: &Connection, id: &str) -> Option<Chat> {
        let (name, unread, created_at) = c
            .query_row("SELECT name, unread, created_at FROM chats WHERE id = ?", [id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?, r.get::<_, i64>(2)?))
            })
            .optional()
            .ok()
            .flatten()?;
        let mut s = c.prepare("SELECT bot_id FROM chat_members WHERE chat_id = ? ORDER BY rowid").unwrap();
        let members = s.query_map([id], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();
        Some(Chat { id: id.to_string(), name, members, unread, created_at })
    }

    pub fn chats(&self) -> Vec<Chat> {
        let c = self.c();
        let mut s = c.prepare("SELECT id FROM chats ORDER BY created_at").unwrap();
        let ids: Vec<String> = s.query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();
        ids.iter().filter_map(|id| self.chat_row(&c, id)).collect()
    }

    pub fn chat(&self, id: &str) -> Option<Chat> {
        let c = self.c();
        self.chat_row(&c, id)
    }

    pub fn create_chat(&self, name: &str, members: &[String]) -> Chat {
        let id = crate::short_id();
        let c = self.c();
        c.execute("INSERT INTO chats (id, name, created_at) VALUES (?, ?, ?)", params![id, name, now()]).unwrap();
        for m in members {
            c.execute("INSERT OR IGNORE INTO chat_members (chat_id, bot_id) VALUES (?, ?)", params![id, m]).unwrap();
        }
        drop(c);
        self.chat(&id).unwrap()
    }

    pub fn delete_chat(&self, id: &str) {
        let c = self.c();
        c.execute("DELETE FROM messages WHERE chat_id = ?", [id]).unwrap();
        c.execute("DELETE FROM chat_members WHERE chat_id = ?", [id]).unwrap();
        c.execute("DELETE FROM chats WHERE id = ?", [id]).unwrap();
    }

    pub fn set_chat_unread(&self, id: &str, unread: bool) {
        self.c().execute("UPDATE chats SET unread = ? WHERE id = ?", params![unread, id]).unwrap();
    }

    /// Visible group messages (the hidden per-Bot prompt carriers are role 'group').
    pub fn group_messages(&self, chat_id: &str, limit: i64) -> Vec<Message> {
        let c = self.c();
        let mut s = c
            .prepare("SELECT * FROM (SELECT * FROM messages WHERE chat_id = ? AND role IN ('user', 'bot', 'system') ORDER BY id DESC LIMIT ?) ORDER BY id")
            .unwrap();
        s.query_map(params![chat_id, limit], message_row).unwrap().filter_map(Result::ok).collect()
    }

    pub fn last_group_message(&self, chat_id: &str) -> Option<Message> {
        self.c()
            .query_row(
                "SELECT * FROM messages WHERE chat_id = ? AND role IN ('user', 'bot') ORDER BY id DESC LIMIT 1",
                [chat_id],
                message_row,
            )
            .optional()
            .ok()
            .flatten()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_group_message(&self, chat_id: &str, bot_id: &str, role: &str, text: &str, question: Option<&Value>, error: bool, status: Option<&str>) -> Message {
        let c = self.c();
        c.execute(
            "INSERT INTO messages (bot_id, chat_id, role, text, question, error, status, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![bot_id, chat_id, role, text, question.map(|q| q.to_string()), error, status, now()],
        )
        .unwrap();
        let id = c.last_insert_rowid();
        drop(c);
        self.message(id).unwrap()
    }

    /// A Bot's group replies written after message `after`.
    pub fn group_replies_after(&self, chat_id: &str, bot_id: &str, after: i64) -> Vec<Message> {
        let c = self.c();
        let mut s = c
            .prepare("SELECT * FROM messages WHERE chat_id = ? AND bot_id = ? AND id > ? AND role = 'bot' ORDER BY id")
            .unwrap();
        s.query_map(params![chat_id, bot_id, after], message_row).unwrap().filter_map(Result::ok).collect()
    }

    // Routines

    pub fn routines(&self, bot_id: Option<&str>) -> Vec<Routine> {
        let c = self.c();
        let mut s = c
            .prepare("SELECT * FROM routines WHERE ?1 IS NULL OR bot_id = ?1 ORDER BY created_at")
            .unwrap();
        s.query_map([bot_id], routine_row).unwrap().filter_map(Result::ok).collect()
    }

    pub fn routine(&self, id: &str) -> Option<Routine> {
        self.c().query_row("SELECT * FROM routines WHERE id = ?", [id], routine_row).optional().ok().flatten()
    }

    pub fn add_routine(&self, bot_id: &str, name: &str, cron: &str, instruction: &str) -> Routine {
        let id = crate::short_id();
        self.c()
            .execute(
                "INSERT INTO routines (id, bot_id, name, cron, instruction, created_at) VALUES (?, ?, ?, ?, ?, ?)",
                params![id, bot_id, name, cron, instruction, now()],
            )
            .unwrap();
        self.routine(&id).unwrap()
    }

    pub fn update_routine(&self, id: &str, name: Option<&str>, cron: Option<&str>, instruction: Option<&str>, enabled: Option<bool>) {
        let c = self.c();
        let set = |col: &str, v: &dyn rusqlite::ToSql| {
            c.execute(&format!("UPDATE routines SET {col} = ? WHERE id = ?"), params![v, id]).unwrap();
        };
        if let Some(v) = name { set("name", &v) }
        if let Some(v) = cron { set("cron", &v) }
        if let Some(v) = instruction { set("instruction", &v) }
        if let Some(v) = enabled { set("enabled", &v) }
    }

    pub fn routine_ran(&self, id: &str, at: i64) {
        self.c().execute("UPDATE routines SET last_run_at = ? WHERE id = ?", params![at, id]).unwrap();
    }

    pub fn delete_routine(&self, id: &str) {
        self.c().execute("DELETE FROM routines WHERE id = ?", [id]).unwrap();
    }

    // Reactions

    /// Toggle one emoji on a message. Returns the updated message.
    pub fn toggle_reaction(&self, id: i64, emoji: &str) -> Option<Message> {
        let m = self.message(id)?;
        let mut rx = if m.reactions.is_object() { m.reactions.clone() } else { serde_json::json!({}) };
        let cur = rx.get(emoji).and_then(Value::as_i64).unwrap_or(0);
        if cur > 0 {
            rx.as_object_mut().unwrap().remove(emoji);
        } else {
            rx[emoji] = serde_json::json!(1);
        }
        self.c().execute("UPDATE messages SET reactions = ? WHERE id = ?", params![rx.to_string(), id]).unwrap();
        self.message(id)
    }

    pub fn counts(&self) -> (i64, i64, i64) {
        let c = self.c();
        let n = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
        (n("SELECT COUNT(*) FROM messages"), n("SELECT COUNT(*) FROM routines"), n("SELECT COUNT(*) FROM vault_items"))
    }

    // Settings (key/value, values are JSON text)

    pub fn setting(&self, key: &str) -> Option<String> {
        self.c().query_row("SELECT value FROM settings WHERE key = ?", [key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        self.c()
            .execute("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value])
            .unwrap();
    }

    pub fn settings(&self) -> Vec<(String, String)> {
        let c = self.c();
        let mut s = c.prepare("SELECT key, value FROM settings ORDER BY key").unwrap();
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().filter_map(Result::ok).collect()
    }

    // Vault items (fields stored as an opaque string; the API layer encrypts)

    pub fn vault_items(&self) -> Vec<Value> {
        let c = self.c();
        let mut s = c.prepare("SELECT id, type, title, subtitle, fields, hints, created_at FROM vault_items ORDER BY created_at").unwrap();
        s.query_map([], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?, "type": r.get::<_, String>(1)?, "title": r.get::<_, String>(2)?,
                "subtitle": r.get::<_, String>(3)?, "fields": r.get::<_, String>(4)?, "hints": r.get::<_, String>(5)?,
                "createdAt": r.get::<_, i64>(6)?,
            }))
        })
        .unwrap()
        .filter_map(Result::ok)
        .collect()
    }

    pub fn add_vault_item(&self, kind: &str, title: &str, subtitle: &str, fields: &str, hints: &str) -> i64 {
        let c = self.c();
        c.execute(
            "INSERT INTO vault_items (type, title, subtitle, fields, hints, created_at) VALUES (?, ?, ?, ?, ?, ?)",
            params![kind, title, subtitle, fields, hints, now()],
        )
        .unwrap();
        c.last_insert_rowid()
    }

    pub fn update_vault_item(&self, id: i64, title: &str, subtitle: &str, fields: &str, hints: &str) {
        self.c()
            .execute("UPDATE vault_items SET title = ?, subtitle = ?, fields = ?, hints = ? WHERE id = ?", params![title, subtitle, fields, hints, id])
            .unwrap();
    }

    pub fn delete_vault_item(&self, id: i64) {
        self.c().execute("DELETE FROM vault_items WHERE id = ?", [id]).unwrap();
    }
}
