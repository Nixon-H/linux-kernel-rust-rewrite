from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
adds=['#include <linux/rtc.h>','#include <linux/pps_kernel.h>','#include <linux/ssize.h>']
for a in adds:
    if a not in t:
        t=t.rstrip('\n')+'\n'+a+'\n'
h.write_text(t); print('added')
