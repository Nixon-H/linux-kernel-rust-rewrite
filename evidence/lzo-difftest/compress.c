#include <stdio.h>
#include <stdlib.h>
#include <string.h>
// link against system liblzo2
extern int lzo1x_1_compress(const unsigned char *src, size_t src_len, unsigned char *dst, size_t *dst_len, void *wrkmem);
#define HEAP_ALLOC(var,size) malloc(size)
int main(int argc, char **argv) {
    FILE *f = fopen(argv[1], "rb");
    fseek(f, 0, SEEK_END); long len = ftell(f); fseek(f, 0, SEEK_SET);
    unsigned char *data = malloc(len); fread(data, 1, len, f); fclose(f);
    size_t clen = len + len/16 + 64 + 3;
    unsigned char *cbuf = malloc(clen);
    void *wrkmem = malloc(16384L * 16);  // LZO1X_1_MEM_COMPRESS
    int r = lzo1x_1_compress(data, len, cbuf, &clen, wrkmem);
    if (r != 0) { printf("compress failed %d\n", r); return 1; }
    FILE *o = fopen(argv[2], "wb");
    fwrite(cbuf, 1, clen, o); fclose(o);
    return 0;
}
