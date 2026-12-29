"""Linux-only mechanism experiment. This is NOT a benchmark of either Windows app."""
import json, os, psutil, time, statistics, subprocess
from playwright.sync_api import sync_playwright
indices=json.loads(subprocess.check_output(['cargo','run','--quiet','--locked','--example','policy']))
assert indices==list(range(9))
html="""<meta charset=utf-8><body><main></main><script>
const m = document.querySelector('main');
for(let i=0;i<600;i++) {
 const e=document.createElement('p');
 e.textContent='Synthetic row '+i+' '+location.hostname;
 m.append(e);
}
window.payload=new Uint8Array(6*1024*1024).fill(13)
</script>"""
exe=os.environ['CHROMIUM']
def measure():
    time.sleep(1.5)
    reads=[]
    for _ in range(3):
        used=0
        for p in psutil.Process().children(recursive=True):
            try:
                if os.path.realpath(p.exe())==os.path.realpath(exe):
                    used+=p.memory_full_info().pss
            except psutil.NoSuchProcess: pass
        assert used
        reads.append(used)
        time.sleep(.2)
    return round(statistics.median(reads)/1048576,1)
results=[]
with sync_playwright() as pw:
    for i in range(3):
        browser=pw.chromium.launch(headless=True,executable_path=exe)
        ctx=browser.new_context()
        ctx.route('**/*',lambda r:r.fulfill(status=200,content_type='text/html',body=html))
        pages=[]
        for n in range(12):
            p=ctx.new_page()
            p.goto('https://tab%d.test/' % n)
            assert p.evaluate('window.payload.length')==6291456
            pages.append(p)
        before=measure()
        for idx in indices:pages[idx].close()
        assert len(ctx.pages)==3
        after=measure()
        print(browser.version,i+1,before,after,flush=True)
        results.append([before,after])
        browser.close()
    print("Median total PSS MiB, 12 then 3 live pages",*[statistics.median(a) for a in zip(*results)])
