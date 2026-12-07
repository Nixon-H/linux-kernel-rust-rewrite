from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
if '#include <linux/pps_kernel.h>' not in t: h.write_text(t.rstrip('\n')+'\n#include <linux/pps_kernel.h>\n')
print('ok')
