#!/usr/bin/env python3
"""A stand-in `claude` for screen comparisons: the same short turn every run.

Point the app at it with SOLAR_CLAUDE_BINARY (tests/visual/capture.sh does).
- A message that contains "Ask me" gets a question (AskUserQuestion), and the
  turn stays open: the session or Mono waits for your answer.
- Any other message gets one short Markdown reply (prose, a list, code and a
  table), sent at once, then the turn ends.
VISUAL_DONE names a file to create once the reply or the question is out.
No network, no tokens.
"""
import json
import os
import sys
import uuid

MODEL = "claude-replay"
SESSION = str(uuid.uuid4())

REPLY = """Here is the plan for the settings screen.

1. Read the saved preferences once at launch.
2. Keep each toggle's state in the view, and save on change.
3. Show the reset button only when something differs from the default.

```rust
fn save(prefs: &Preferences) -> Result<(), String> {
    store.write("preferences", &prefs.to_json())
}
```

| Setting | Default | Saved |
| --- | --- | --- |
| Reduce motion | Off | On |
| Sound | On | On |

The change touches two files and keeps the existing keys."""

QUESTION = {
    "questions": [{
        "question": "Which folder should I audit first?",
        "header": "Folder",
        "multiSelect": False,
        "options": [
            {"label": "src", "description": "Sources"},
            {"label": "tests", "description": "Tests"},
        ],
    }]
}


def emit(frame):
    sys.stdout.write(json.dumps(frame, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def event(body):
    emit({"type": "stream_event", "session_id": SESSION, "parent_tool_use_id": None,
          "event": body})


def done():
    mark = os.environ.get("VISUAL_DONE")
    if mark:
        open(mark, "a").close()


def reply():
    event({"type": "message_start", "message": {"model": MODEL, "role": "assistant"}})
    event({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}})
    event({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": REPLY}})
    event({"type": "content_block_stop", "index": 0})
    emit({"type": "assistant", "session_id": SESSION, "parent_tool_use_id": None,
          "message": {"model": MODEL, "role": "assistant",
                      "content": [{"type": "text", "text": REPLY}],
                      "usage": {"input_tokens": 1000, "output_tokens": 120}}})
    event({"type": "message_stop"})
    emit({"type": "result", "subtype": "success", "is_error": False, "session_id": SESSION,
          "result": REPLY, "duration_ms": 1200,
          "usage": {"input_tokens": 1000, "output_tokens": 120},
          "modelUsage": {MODEL: {"contextWindow": 200000}}})
    done()


def ask():
    emit({"type": "control_request", "request_id": "visual-question",
          "request": {"subtype": "can_use_tool", "tool_name": "AskUserQuestion",
                      "input": QUESTION}})
    done()


def text_of(frame):
    content = frame.get("message", {}).get("content", "")
    if isinstance(content, str):
        return content
    return " ".join(part.get("text", "") for part in content if isinstance(part, dict))


def main():
    if "--version" in sys.argv[1:] or "-v" in sys.argv[1:]:
        print("2.1.999 (Claude Code replay)")
        return
    for line in sys.stdin:
        try:
            frame = json.loads(line)
        except ValueError:
            continue
        kind = frame.get("type")
        if kind == "control_request":
            answer = {}
            if frame.get("request", {}).get("subtype") == "list_models":
                answer = {"models": [{"value": MODEL, "displayName": "Replay",
                                      "description": "Scripted turn for screen comparisons"}]}
            emit({"type": "control_response",
                  "response": {"subtype": "success", "request_id": frame.get("request_id"),
                               "response": answer}})
            if frame.get("request", {}).get("subtype") == "initialize":
                emit({"type": "system", "subtype": "init", "session_id": SESSION,
                      "model": MODEL, "tools": [], "mcp_servers": []})
        elif kind == "user":
            if "Ask me" in text_of(frame):
                ask()
            else:
                reply()


if __name__ == "__main__":
    main()
