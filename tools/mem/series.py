import os, sys, time, subprocess, json; sys.path.insert(0,'.')
GUEST=os.environ.get('KOH_GUEST','kirill@192.168.128.3')   # ssh-адрес гостя, см. docs/VM.md
from world import World
from battles import battles
N=int(sys.argv[1]); gap=float(sys.argv[2]); tag=sys.argv[3]
rows=[]
for i in range(N):
    t0=time.time()
    subprocess.run(['ssh',GUEST,'powershell -NoProfile -ExecutionPolicy Bypass -File C:\\koh\\mem\\memdump.ps1 -Out C:\\koh\\mem\\s.mem'],check=True,capture_output=True)
    t1=time.time()
    subprocess.run(['scp','-q',GUEST+':C:/koh/mem/s.mem','s.mem'],check=True)
    w=World('s.mem'); gt=w.m.u32(w.G+0x318)
    bs=battles(w)
    row=dict(real=(t0+t1)/2, game=gt, battles=[(hex(b['addr']),b['type'],b['phase'],b['cnt'],b['supply'],b['start']) for b in bs])
    rows.append(row); print(json.dumps(row), flush=True)
    time.sleep(max(0,gap-(time.time()-t0)))
json.dump(rows,open(f'series_{tag}.json','w'))
