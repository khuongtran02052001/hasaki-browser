"""Paired mechanism test on Linux. Neither Windows application runs in this test."""
from pathlib import Path
import json, os, psutil, statistics, subprocess, time
from playwright.sync_api import sync_playwright
exe = Path(os.environ['CHROMIUM']).resolve()
root = Path(__file__).resolve().parents[1]
release = json.loads(subprocess.check_output(['cargo','run','--quiet','--locked','--example','policy20'],cwd=root))
assert release == list(range(17))
def counts():
    server.stdin.write("count\n")
    server.stdin.flush()
    return tuple(int(x) for x in server.stdout.readline().split())
def sample():
    # The browser is the only shell launched by the current test worker.
    time.sleep(3)
    totals=[]
    for i in range(7):
        procs=[]
        for p in psutil.Process().children(recursive=True):
            try:
                if Path(p.exe()).resolve()==exe:
                    procs.append(p.memory_full_info().pss)
            except psutil.NoSuchProcess:
                pass
        assert len(procs)>1, len(procs)
        totals.append(round(sum(procs)/1048576,2))
        if i<6:
            time.sleep(.25)
    return totals
def run(pw, sleep):
    browser=pw.chromium.launch(headless=True,executable_path=str(exe))
    ctx=browser.new_context(viewport={'width':1060,'height':720})
    initial=counts()
    pages=[]
    for n in range(20):
        p=ctx.new_page()
        with p.expect_response(url+'/ready',timeout=15000):
            p.goto(url)
        assert p.evaluate('window.ready && payload.length===6291456') and p.url==url
        pages.append(p)
    assert counts()==(initial[0]+20, initial[1]+20) and len(ctx.pages)==20
    before=sample()
    if sleep:
        for i in release:
            pages[i].close()
    assert len(ctx.pages)==(3 if sleep else 20)
    after=sample()
    result={'version':browser.version,'live':len(ctx.pages),'url':url,'ready':counts()[1]-initial[1],
            'all_PSS_MiB':before,'settled_PSS_MiB':after}
    browser.close()
    return result
if __name__=='__main__':
    results=[]
    print("Linux / Chrome Headless Shell / synthetic local page / process-tree PSS (MiB)")
    print("Same-engine control vs closing 17 pages selected by Rust. Not Chrome vs Gio on Windows.")
    subprocess.run(['cargo','build','--quiet','--locked','--example','test_server'],cwd=root,check=True)
    with subprocess.Popen([str(root/'target/debug/examples/test_server')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as server:
        url=server.stdout.readline().strip()
        assert url.startswith('http://127.0.0.1:')
        try:
            with sync_playwright() as pw:
                for idx in range(5):
                    for sleep in ([False,True] if idx%2==0 else [True,False]):
                        r=run(pw,sleep)
                        results.append({'pair':idx+1,**r})
                        print(idx+1,r['version'],r['ready'],'->',r['live'],*[statistics.median(r[k]) for k in ('all_PSS_MiB','settled_PSS_MiB')],flush=True)
            assert counts()==(200,200)
        finally:
            server.stdin.write('end\n')
            server.stdin.flush()
    medians=[statistics.median(statistics.median(r['settled_PSS_MiB']) for r in results if r['live']==k) for k in (20,3)]
    print('20/3 medians MiB:',medians,'relative change: %.1f%%'%((medians[1]/medians[0]-1)*100))
    (root/'logs/measure20.json').write_text(json.dumps(results,indent=2)+'\n')
