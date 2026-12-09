export const SCHEMA_VERSION = '1';

export const SCHEMA_SQL = `
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS learner_profile (
  id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL DEFAULT 'Learner',
  target_track TEXT NOT NULL DEFAULT 'A',
  experience_level TEXT NOT NULL DEFAULT 'absolute_beginner',
  goals TEXT NOT NULL DEFAULT '',
  preferred_locale TEXT NOT NULL DEFAULT 'vi',
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chapter_progress (
  chapter_id TEXT PRIMARY KEY,
  completed_sections_json TEXT NOT NULL DEFAULT '[]',
  is_completed INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS quiz_attempts (
  quiz_id TEXT PRIMARY KEY,
  score INTEGER NOT NULL,
  total INTEGER NOT NULL,
  attempted_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS roadmaps (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  target_track TEXT NOT NULL,
  experience_level TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS roadmap_steps (
  id TEXT PRIMARY KEY,
  roadmap_id TEXT NOT NULL,
  position INTEGER NOT NULL,
  phase TEXT NOT NULL,
  title TEXT NOT NULL,
  rationale TEXT NOT NULL,
  chapter_id TEXT,
  resource_url TEXT,
  resource_title TEXT,
  command_hint TEXT,
  est_minutes INTEGER NOT NULL DEFAULT 25,
  status TEXT NOT NULL DEFAULT 'pending',
  notes TEXT NOT NULL DEFAULT '',
  FOREIGN KEY (roadmap_id) REFERENCES roadmaps(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chat_sessions (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_messages (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL,
  role TEXT NOT NULL,
  content TEXT NOT NULL,
  tool_calls_json TEXT,
  tool_results_json TEXT,
  diagram_spec_json TEXT,
  question_spec_json TEXT,
  active_skills_json TEXT,
  created_at TEXT NOT NULL,
  FOREIGN KEY (session_id) REFERENCES chat_sessions(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS mastery_notes (
  id TEXT PRIMARY KEY,
  topic TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'learning',
  note TEXT NOT NULL,
  related_chapter_id TEXT,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_config (
  id TEXT PRIMARY KEY,
  provider_mode TEXT NOT NULL DEFAULT 'ollama-local',
  base_url TEXT NOT NULL DEFAULT 'http://127.0.0.1:11434',
  model TEXT NOT NULL DEFAULT 'qwen2.5:7b',
  api_key TEXT NOT NULL DEFAULT '',
  system_style TEXT NOT NULL DEFAULT 'ste100',
  temperature REAL NOT NULL DEFAULT 0.25,
  enabled_skills_json TEXT NOT NULL DEFAULT '["diagram-design","tech-me","site-curriculum","ste100-clarity","grill-me"]',
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS knowledge_index (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  topic_id INTEGER,
  title_en TEXT NOT NULL,
  title_vi TEXT NOT NULL,
  summary_en TEXT NOT NULL,
  summary_vi TEXT NOT NULL,
  tags TEXT NOT NULL DEFAULT '',
  route_or_url TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_roadmap_steps_parent ON roadmap_steps(roadmap_id, position);
CREATE INDEX IF NOT EXISTS idx_chat_messages_session ON chat_messages(session_id, created_at);
CREATE INDEX IF NOT EXISTS idx_knowledge_kind ON knowledge_index(kind);
`;
