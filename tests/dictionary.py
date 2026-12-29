"""Check every generated block and redirect without fetching the original dataset."""
from pathlib import Path
from bisect import bisect_right
import json, gzip
folder=Path(__file__).resolve().parents[1]/'extension'/'translate'/'lex'
index=json.loads((folder/'index.json').read_bytes())
starts=index['starts']
def js(s):return s.encode('utf-16-be')
sorted_keys=list(map(js,starts))
assert sorted_keys==sorted(sorted_keys)
words=set(); redirects={};count=0
for i,first in enumerate(starts):
    block=gzip.decompress((folder/f'{i}.bin').read_bytes())
    assert len(block)<=index['max_unpacked']
    rows=json.loads(block)
    assert list(rows)[0]==first and len(rows)<=640
    for key,value in rows.items():
        count+=1
        assert bisect_right(sorted_keys,js(key))-1==i
        if isinstance(value,str):redirects[key]=value
        else:
            ipa,senses=value
            assert senses and all(isinstance(t,str) and ls and all(isinstance(m,str) and m for m in ls) for t,ls in senses)
            words.add(key)
assert set(redirects.values())<=words and not (set(redirects)&words)
assert count==index['keys']==len(words)+len(redirects)
assert len(words)==index['words']
assert redirects['ran']=='run' and redirects['children']=='child'
print(f"PASS {len(starts)} blocks, {len(words)} headwords / phrases, {len(redirects)} redirects, {count} lookup keys")
