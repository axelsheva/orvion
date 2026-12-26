#!/usr/bin/env bash
# Запуск агента: launch.sh <порт входа в машину> <файл ключа> <файл задания> <папка результата>. Рядом лежит shell.py.
# Среда процесса пустая, настройки, память, скиллы, хуки и встроенные инструменты выключены. Папка запуска новая и пустая.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); port=$1; key=$(realpath "$2"); task=$(realpath "$3"); out=$(mkdir -p "$4" && cd "$4" && pwd)
enter="ssh -F /dev/null -a -o IdentitiesOnly=yes -o LogLevel=ERROR -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ServerAliveInterval=30 -i $key -p $port ubuntu@127.0.0.1"
python3 - "$here/shell.py" "$enter" "$out/journal.txt" > "$out/tool.json" <<'P'
import json, sys
print(json.dumps({"mcpServers": {"machine": {"command": "python3", "args": [sys.argv[1]], "env": {"SHELL_TARGET": sys.argv[2], "SHELL_LOG": sys.argv[3]}}}}))
P
cd "$(mktemp -d)"
exec env -i HOME="$HOME" USER="$USER" PATH="$PATH" TERM=dumb LANG=en_US.UTF-8 MCP_TOOL_TIMEOUT=3900000 MCP_TIMEOUT=60000 \
  claude -p --restricted --setting-sources "" --strict-mcp-config --mcp-config "$out/tool.json" \
  --tools "" --allowedTools mcp__machine__run --disable-slash-commands --no-session-persistence \
  --model sonnet --effort high --system-prompt "You are an engineer. You work only in the machine that the tool run gives you." \
  --output-format stream-json --verbose "$(cat "$task")" > "$out/process.jsonl" 2> "$out/process.err" < /dev/null
