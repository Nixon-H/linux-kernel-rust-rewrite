#include <asm/processor.h>
#include <linux/stddef.h>
unsigned long probe_cap_offset(void) { return offsetof(struct cpuinfo_x86, x86_capability); }
unsigned long probe_ospke_byte_offset(void) { return offsetof(struct cpuinfo_x86, x86_capability) + (X86_FEATURE_OSPKE / 32) * 4 + ((X86_FEATURE_OSPKE % 32) / 8); }
unsigned long probe_ospke_bit(void) { return X86_FEATURE_OSPKE; }
