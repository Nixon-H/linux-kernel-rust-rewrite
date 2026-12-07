from pathlib import Path
p=Path('/home/ubuntu/zcode-lockdep-src/drivers/clk/actions/owl-reset_rust.rs')
lines=p.read_text().splitlines()
for i,l in enumerate(lines):
    if '.sub(core::mem::offset_of!' in l and 'unsafe' not in l:
        lines[i]='    unsafe { '+l.strip()+' }'
        print('fixed line',i+1)
p.write_text('\n'.join(lines)+'\n')
