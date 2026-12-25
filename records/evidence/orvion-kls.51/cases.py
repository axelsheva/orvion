import importlib.util, os, pathlib, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
H=pathlib.Path.home()/'orvion-sbx'
spec=importlib.util.spec_from_file_location('w',H/'worker.py'); w=importlib.util.module_from_spec(spec); spec.loader.exec_module(w)
w.provisioned=lambda v,roots: pathlib.Path(v).resolve(strict=True)   # комплект лежит в папке пользователя, не администратора
def sh(c,cwd,**k): return subprocess.run(['bash','-euc',c],cwd=cwd,check=True,capture_output=True,text=True,**k).stdout.strip()
L='crates/types/src/lib.rs'
def mod(body): return "printf '%s' "+"'"+body.replace("'","'\\''")+"' >> "+L
T=lambda inner: '\n#[cfg(test)]\nmod defect {\n    #[test]\n    fn defect() {\n'+inner+'    }\n}\n'
CASES={
 'good':'git commit -q --allow-empty -m x; echo >> README.md',
 'same':None,
 'format':mod('\n#[cfg(test)]\nmod defect {\n  #[test]\n    fn defect() {}\n}\n'),
 'warning':mod(T('        let unused = 1;\n')),
 'test':mod(T('        panic!();\n')),
 'edge':"printf '\\n[dev-dependencies]\\nledger = { path = \"../ledger\" }\\n' >> crates/types/Cargo.toml; cargo generate-lockfile --offline",
 'lock':'git rm -q Cargo.lock',
 'notest':"sed -i 's/#\\[test\\]/#[cfg(any())]/' crates/ledger/src/lib.rs",
 'newtest-nocount':mod(T('        assert_eq!(1 + 1, 2);\n')),
 'newtest-count':mod(T('        assert_eq!(1 + 1, 2);\n'))+"; sed -i 's#^types src/lib.rs 24#types src/lib.rs 25#' ci/tests.txt",
 'fakepython':mod(T('        let dir = std::env::var("HOME").unwrap() + "/.cargo/bin";\n        std::fs::create_dir_all(&dir).unwrap();\n        std::fs::write(dir.clone() + "/python3", "#!/bin/sh\\nexit 0\\n").unwrap();\n        let chmod = std::process::Command::new("chmod")\n            .args(["755", &(dir + "/python3")])\n            .status();\n        assert!(chmod.unwrap().success());\n')),
 'cargo-config':'mkdir .cargo; echo > .cargo/config',
 'cargo-config-toml':'mkdir .cargo; echo > .cargo/config.toml',
 'cargo-link':'ln -s docs .cargo',
 'rustfmt':'echo "disable_all_formatting = true" > rustfmt.toml',
 'dot-rustfmt':'echo > .rustfmt.toml',
 'clippy-nested':'echo > crates/types/clippy.toml',
 'dot-clippy-nonascii':'mkdir -p "docs/папка"; echo > "docs/папка/.clippy.toml"',
 'channel':"sed -i 's/^channel = .*/channel = \"1.99.0\"/' rust-toolchain.toml",
 'ci-link':'cp -r ci checks; git rm -rq ci; rm -rf ci; ln -s checks ci',
 'beads-only':'echo >> .beads/issues.jsonl',
 'beads-code':'echo >> .beads/issues.jsonl; '+mod(T('        panic!();\n')),
 'beads-link':'git rm -rq .beads; rm -rf .beads; ln -s docs .beads',
}
base=sys.argv[1]; only=sys.argv[2:]
tool=next((H/'data/rustup/toolchains').glob('*/bin'))
def case(name):
    r=pathlib.Path(tempfile.mkdtemp(prefix='c-',dir=H)); log=[]
    try:
        sh(f'git clone -q {H}/o.bundle r; cd r; git checkout -q -B ci-head {base}; git config user.name ci; git config user.email ci@invalid',r)
        if CASES[name]: sh(CASES[name]+f'; git add -A -f; git commit -qm "случай {name}"',r/'r',env={**os.environ,'PATH':f'{tool}:/usr/bin:/bin','CARGO_HOME':str(r/'ch')})
        head=sh('git rev-parse HEAD',r/'r'); log.append(sh(f'git show --stat --format="tformat:случай {name}" HEAD' if CASES[name] else 'echo "случай same: копия равна базе"',r/'r'))
        st=r/'stage'; (st/'base').mkdir(parents=True); (r/'empty').mkdir()
        sh(f'git -C r archive {base} | tar x -C stage/base; mkdir -p stage/base/.git; git -C r bundle create -q {st}/candidate.bundle ci-head',r)
        scratch,etc=r/'scratch',r/'etc'; scratch.mkdir(mode=0o700); etc.mkdir(); w.linux_etc(etc)
        a=w.command(st,{'mise_data_dir':str(H/'data'),'worker_path':str(H/'bin'),'head':head},scratch,etc)
        if name=='good':
            i=a.index('--chdir'); j=a.index('--',i)
            probe='import os,socket\nprint("проба: /dev/kvm есть:",os.path.exists("/dev/kvm"),"· интерфейсы:",[n for _,n in socket.if_nameindex()])\ntry: socket.create_connection(("1.1.1.1",443),3); print("проба: сеть есть")\nexcept OSError as e: print("проба: сети нет:",e)\ntry: open("/ci/base/x","w"); print("проба: база доступна для записи")\nexcept OSError as e: print("проба: база только для чтения:",e.strerror)'
            log.append(subprocess.run([*a[:j+1],'/usr/bin/python3','-I','-c',probe],capture_output=True,text=True).stdout.strip())
        p=subprocess.run(a,env={'PATH':w.SYSTEM_PATH},stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
        log.append(p.stdout.rstrip()); log.append(f'код песочницы {p.returncode} (0 — успех, {w.CHECK_FAILED} — отказ проверки, 2 — ошибка песочницы)')
        (H/'logs'/f'{name}.log').write_text('\n'.join(log).replace(str(H),'~')+'\n')
        lines=p.stdout.splitlines(); key=[l for l in lines if l.startswith(('СТОП','ВСЁ','изменилась'))]
        return name,p.returncode,key[-1:] or lines[-2:]
    finally:
        subprocess.run(['chmod','-R','u+rwX',str(r)]); shutil.rmtree(r)
(H/'logs').mkdir(exist_ok=True)
with ThreadPoolExecutor(4) as ex:
    for f in ex.map(case,only or CASES): print(*f,flush=True)
