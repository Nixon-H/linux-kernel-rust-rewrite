from pathlib import Path
K=Path('/home/ubuntu/kernel2')
allc=[p for p in K.rglob('*.c') if not str(p.relative_to(K)).startswith(('tools/','scripts/'))]
B=[(2048,'<=2KB'),(4096,'<=4KB'),(8192,'<=8KB'),(16384,'<=16KB'),(32768,'<=32KB'),(65536,'<=64KB'),(10**9,'>64KB')]
tot={n:0 for _,n in B}; done={n:0 for _,n in B}
for p in allc:
    try: sz=p.stat().st_size
    except Exception: continue
    for lim,name in B:
        if sz<=lim: tot[name]+=1; break
    if (p.parent/(p.stem+'_rust.rs')).is_file():
        for lim,name in B:
            if sz<=lim: done[name]+=1; break
for _,n in B: print(f'{n:8s} {done[n]:6d}/{tot[n]:6d} {100*done[n]/max(1,tot[n]):5.1f}%')
print('ALL', sum(done.values()), '/', len(allc), f'{100*sum(done.values())/len(allc):.1f}%')
