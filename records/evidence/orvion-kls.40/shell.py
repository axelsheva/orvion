"""Единственный инструмент агента, который повторяет сборку: команда в чистой машине. Сервер MCP через stdio.

Журнал ведёт этот файл, а не агент: каждая команда, её код, время и полный вывод.
Среда: SHELL_TARGET — команда входа в машину (ssh …), SHELL_LOG — файл журнала.
"""
import datetime, json, os, shlex, subprocess, sys

TARGET, LOG = shlex.split(os.environ["SHELL_TARGET"]), os.environ["SHELL_LOG"]
LIMIT = 30_000  # знаков в ответе агенту, в журнале вывод полный
TOOL = {
    "name": "run",
    "description": "Run a bash command in a clean Linux virtual machine and return its exit code and output. "
                   "Each call is a new shell in the home directory. A call can last up to 60 minutes. "
                   "A long output is cut in the middle; redirect it to a file to read all of it.",
    "inputSchema": {"type": "object", "properties": {"command": {"type": "string"}}, "required": ["command"]},
}


def note(text):
    with open(LOG, "a", encoding="utf-8") as log:
        log.write(text)


def run(command):
    start = datetime.datetime.now(datetime.timezone.utc)
    note(f"=== {start:%FT%TZ} команда\n{command}\n--- вывод\n")
    try:
        # Команда идёт аргументом: через stdin её остаток съела бы программа, которая сама читает stdin.
        done = subprocess.run([*TARGET, "bash", "-c", shlex.quote(command)], stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=3600)
        code, out = done.returncode, done.stdout.decode("utf-8", "replace")
    except subprocess.TimeoutExpired as error:
        code, out = "нет, прошло 60 минут", (error.stdout or b"").decode("utf-8", "replace")
    seconds = (datetime.datetime.now(datetime.timezone.utc) - start).total_seconds()
    note(f"{out}\n--- код {code}, {seconds:.0f} с\n\n")
    if len(out) > LIMIT:
        out = out[:LIMIT // 2] + f"\n[... cut {len(out) - LIMIT} characters ...]\n" + out[-LIMIT // 2:]
    return f"exit code: {code}\n{out}"


for line in sys.stdin:
    ask = json.loads(line)
    if "id" not in ask:
        continue
    method, params = ask["method"], ask.get("params", {})
    answer = {"jsonrpc": "2.0", "id": ask["id"]}
    if method == "initialize":
        answer["result"] = {"protocolVersion": params["protocolVersion"], "capabilities": {"tools": {}},
                            "serverInfo": {"name": "machine", "version": "1"}}
    elif method == "tools/list":
        answer["result"] = {"tools": [TOOL]}
    elif method == "tools/call" and params["name"] == "run":
        answer["result"] = {"content": [{"type": "text", "text": run(params["arguments"]["command"])}]}
    elif method == "ping":
        answer["result"] = {}
    else:
        answer["error"] = {"code": -32601, "message": f"unknown method {method}"}
    print(json.dumps(answer, ensure_ascii=False), flush=True)
