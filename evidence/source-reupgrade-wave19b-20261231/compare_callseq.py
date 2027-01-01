#!/usr/bin/env python3
import subprocess,re,sys,json,difflib

HELPER_MAP={
 '_RNvNtCs12gA8s6l4e6_5vma_c10vma_munmap14vms_clear_ptes':'rust-internal:vms_clear_ptes',
 '_RNvNtCs12gA8s6l4e6_5vma_c10vma_munmap17acct_stack_growth':'rust-internal:acct_stack_growth',
 '_RNvNtCs12gA8s6l4e6_5vma_c10vma_munmap21vms_abort_munmap_vmas':'rust-internal:vms_abort_munmap_vmas',
 '_RNvNtCs12gA8s6l4e6_5vma_c8vma_mmap15___mmap_complete':'rust-internal:__mmap_complete',
 '_RNvNtCs12gA8s6l4e6_5vma_c8vma_mmap21vma_mmu_pagesize_body':'rust-internal:vma_mmu_pagesize_body',
 '_RNvNtCs2MfcWOtop2X_13vma_test_root10vma_munmap14vms_clear_ptes':'rust-internal:vms_clear_ptes',
 '_RNvNtCs2MfcWOtop2X_13vma_test_root10vma_munmap17acct_stack_growth':'rust-internal:acct_stack_growth',
 '_RNvNtCs2MfcWOtop2X_13vma_test_root10vma_munmap21vms_abort_munmap_vmas':'rust-internal:vms_abort_munmap_vmas',
 '_RNvNtCs2MfcWOtop2X_13vma_test_root8vma_mmap15___mmap_complete':'rust-internal:__mmap_complete',
 '_RNvNtCs2MfcWOtop2X_13vma_test_root8vma_mmap21vma_mmu_pagesize_body':'rust-internal:vma_mmu_pagesize_body',
}

def normsym(sym):
    sym=re.sub(r'-0x[0-9a-f]+$','',sym)
    sym=re.sub(r'\+0x[0-9a-f]+$','',sym)
    sym=HELPER_MAP.get(sym,sym)
    # vma.c has exactly one bss-local object; GCC uses a section relocation for it.
    if sym=='.bss': sym='mm_all_locks_mutex'
    return sym

def parse(path):
    out=subprocess.check_output(['objdump','-dr','--no-show-raw-insn',path],text=True,stderr=subprocess.DEVNULL)
    funcs={}
    cur=None
    for raw in out.splitlines():
        m=re.match(r'^[0-9a-f]+ <([^>]+)>:',raw)
        if m:
            cur=m.group(1)
            funcs.setdefault(cur,[])
            continue
        if cur is None: continue
        rm=re.match(r'^\s*([0-9a-f]+):\s+R_X86_64_\S+\s+([^\s]+)',raw)
        if rm:
            funcs[cur].append((int(rm.group(1),16),'reloc',normsym(rm.group(2))))
            continue
        im=re.match(r'^\s*([0-9a-f]+):\s+([^ \t]+)\s*(.*)$',raw)
        if im:
            addr=int(im.group(1),16); op=im.group(2); rest=im.group(3).strip()
            if op.startswith('call'):
                target=None
                mm=re.search(r'<([^>+]+)(?:\+0x[0-9a-f]+)?>',rest)
                if mm: target=normsym(mm.group(1))
                elif '*' in rest: target='INDIRECT'
                else: target='NUMERIC'
                funcs[cur].append((addr,'call',target))
    combined={}
    for f,items0 in funcs.items():
        items=sorted(items0)
        seq=[]; skip=set()
        # identify call-associated PLT relocations (call rel32 displacement starts at addr+1)
        reloc_by_addr={a:(k,v) for a,k,v in items if k=='reloc'}
        for a,k,v in items:
            if (a,k) in skip: continue
            if k=='call':
                rr=reloc_by_addr.get(a+1)
                if rr:
                    seq.append('call:'+rr[1]); skip.add((a+1,'reloc'))
                else:
                    seq.append('call:'+str(v))
            elif k=='reloc':
                seq.append('ref:'+v)
        combined[f]=seq
    return combined

def compare(a,b):
    fa=parse(a); fb=parse(b)
    common=sorted(set(fa)&set(fb))
    rows=[]; equal=[]
    for f in common:
        if fa[f]==fb[f]: equal.append(f)
        else: rows.append((f,fa[f],fb[f]))
    return {'equal':equal,'different':rows,'only_a':sorted(set(fa)-set(fb)),'only_b':sorted(set(fb)-set(fa)),'a':fa,'b':fb}

if __name__=='__main__':
    r=compare(sys.argv[1],sys.argv[2])
    print(f"common functions {len(set(r['a'])&set(r['b']))}; exact relocation/call sequences {len(r['equal'])}; differing {len(r['different'])}")
    print('only-left',r['only_a'])
    print('only-right',r['only_b'])
    for f,a,b in r['different']:
        print(f"## {f}: left {len(a)} right {len(b)}")
        print('\n'.join(difflib.unified_diff(a,b,fromfile='left',tofile='right',lineterm='')))
    if '--json' in sys.argv:
        json.dump({'equal':r['equal'],'different':[(f,a,b) for f,a,b in r['different']], 'only_a':r['only_a'],'only_b':r['only_b']},open(sys.argv[3],'w'),indent=1)
