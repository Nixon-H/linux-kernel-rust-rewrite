import subprocess, os
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); build='/home/ubuntu/zcode-wave-build'
files=['drivers/clk/actions/owl-common','drivers/clk/bcm/clk-bcm63xx','drivers/clk/bcm/clk-bcm2711-dvp','lib/crypto/mpi/mpi-cmp','drivers/acpi/debugfs','lib/crypto/mpi/mpi-add','lib/crypto/mpi/mpi-bit']
env=dict(os.environ)
env['PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:'+env['PATH']
env['LIBCLANG_PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib'
for f in files:
    rs=root/(f+'_rust.rs')
    if not rs.exists(): print('NORS',f); continue
    r=subprocess.run(['make','O='+build,'LLVM=1','-j8',f+'_rust.o'],cwd=root,env=env,capture_output=True,text=True)
    print('RC',r.returncode,f)
