// reference oracle implementation compiled from pristine source
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32; typedef unsigned long long u64;
#define unlikely(x) __builtin_expect(!!(x), 0)
#define likely(x) __builtin_expect(!!(x), 1)
#define LZO1X_MEM_COMPRESS 0
// minimal lzodefs inline replacements
#define get_unaligned_le16(p) (*(const u16*)(p))
#define get_unaligned(p) (*(p))
#define put_unaligned(v,p) (*(p) = (v))
extern int lzo1x_decompress_safe_ref(const unsigned char *in, size_t in_len, unsigned char *out, size_t *out_len);
extern int lzo1x_decompress_safe(const unsigned char *in, size_t in_len, unsigned char *out, size_t *out_len);
int main(int argc, char **argv) {
    // read compressed input and expected output from files
    FILE *f = fopen(argv[1], "rb");
    fseek(f, 0, SEEK_END); long clen = ftell(f); fseek(f, 0, SEEK_SET);
    unsigned char *cbuf = malloc(clen); fread(cbuf, 1, clen, f); fclose(f);
    f = fopen(argv[2], "rb");
    fseek(f, 0, SEEK_END); long ulen = ftell(f); fseek(f, 0, SEEK_SET);
    unsigned char *expected = malloc(ulen); fread(expected, 1, ulen, f); fclose(f);
    // rust implementation
    unsigned char *out1 = calloc(ulen + 1024, 1);
    size_t olen1 = ulen + 512;
    int r1 = lzo1x_decompress_safe(cbuf, clen, out1, &olen1);
    // reference
    unsigned char *out2 = calloc(ulen + 1024, 1);
    size_t olen2 = ulen + 512;
    int r2 = lzo1x_decompress_safe_ref(cbuf, clen, out2, &olen2);
    int pass = (r1 == r2) && (olen1 == olen2) && (olen1 == (size_t)ulen) && !memcmp(out1, expected, ulen) && !memcmp(out2, expected, ulen) && !memcmp(out1, out2, olen1);
    printf("rust: ret=%d len=%zu | ref: ret=%d len=%zu | expected len=%ld | %s\n",
           r1, olen1, r2, olen2, ulen, pass ? "MATCH-PASS" : "MISMATCH");
    if (!pass) {
        for (size_t i = 0; i < olen1 && i < (size_t)ulen; i++)
            if (out1[i] != expected[i]) { printf("first rust-vs-expected diff at %zu: %02x vs %02x\n", i, out1[i], expected[i]); break; }
        for (size_t i = 0; i < olen1 && i < olen2; i++)
            if (out1[i] != out2[i]) { printf("first rust-vs-ref diff at %zu: %02x vs %02x\n", i, out1[i], out2[i]); break; }
    }
    return pass ? 0 : 1;
}
