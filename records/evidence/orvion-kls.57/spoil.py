import os, re, subprocess, sys
os.chdir(sys.argv[1])
EX, A19 = 'docs/d3/a10-examples.md', 'docs/d4/a19-verification.md'
S = 'Начислено 9: 6 на распределение и 3 валидаторам.'
row = next(l for l in open(A19) if l.startswith('| Возврат и закрытие приложения |'))
cases = [
    ('без порчи', EX, S, S),
    ('начислено 9 → 8', EX, S, S.replace('9:', '8:')),
    ('распределение 6 → 7', EX, S, S.replace('6 на', '7 на')),
    ('валидаторам 3 → 2', EX, S, S.replace('3 вал', '2 вал')),
    ('в A19 нет строки приложения', A19, row, ''),
]
for name, path, old, new in cases:
    text = open(path).read(); assert text.count(old) == 1
    open(path, 'w').write(text.replace(old, new))
    try:
        r = subprocess.run(['cargo', 'test', '--locked', '-p', 'integration-tests', '--lib', '--', 'e17_', 'e18_', 'every_cell'], capture_output=True, text=True)
    finally:
        open(path, 'w').write(text)
    failed = sorted(set(re.findall(r'^test (\S+) \.\.\. FAILED', r.stdout, re.M)))
    print(f'{name}: код {r.returncode}, упали: {", ".join(failed) or "нет"}')
