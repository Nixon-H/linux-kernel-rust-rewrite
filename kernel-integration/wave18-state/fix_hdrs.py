from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
t=t.replace('#include <linux/ssize.h>\n','').replace('#include <linux/pps_kernel.h>\n','')
h.write_text(t); print('cleaned')
