// Differential host harness: pristine C oracle uuid.o vs genuine Rust port.
// Validation-only tooling; neither the harness nor the renamed oracle
// participates in the kernel build.  Both objects share the harness-provided
// _ctype, hex_to_bin, and get_random_bytes, so divergences in logic appear
// as byte differences in compared outputs.
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define _U 0x01
#define _L 0x02
#define _D 0x04
#define _C 0x08
#define _P 0x10
#define _S 0x20
#define _X 0x40
#define _SP 0x80
const unsigned char _ctype[] = {
_C,_C,_C,_C,_C,_C,_C,_C,
_C,_C|_S,_C|_S,_C|_S,_C|_S,_C|_S,_C,_C,
_C,_C,_C,_C,_C,_C,_C,_C,
_C,_C,_C,_C,_C,_C,_C,_C,
_S|_SP,_P,_P,_P,_P,_P,_P,_P,
_P,_P,_P,_P,_P,_P,_P,_P,
_D,_D,_D,_D,_D,_D,_D,_D,
_D,_D,_P,_P,_P,_P,_P,_P,
_P,_U|_X,_U|_X,_U|_X,_U|_X,_U|_X,_U|_X,_U,
_U,_U,_U,_U,_U,_U,_U,_U,
_U,_U,_U,_U,_U,_U,_U,_U,
_U,_U,_U,_P,_P,_P,_P,_P,
_P,_L|_X,_L|_X,_L|_X,_L|_X,_L|_X,_L|_X,_L,
_L,_L,_L,_L,_L,_L,_L,_L,
_L,_L,_L,_L,_L,_L,_L,_L,
_L,_L,_L,_P,_P,_P,_P,_C,
0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
_S|_SP,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,
_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,
_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,
_U,_U,_U,_U,_U,_U,_U,_P,_U,_U,_U,_U,_U,_U,_U,_L,
_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,
_L,_L,_L,_L,_L,_L,_L,_P,_L,_L,_L,_L,_L,_L,_L,_L};

// Exact upstream hex_to_bin semantics, shared by both objects under test.
int hex_to_bin(char ch)
{
    unsigned char c = (unsigned char)ch;
    if (c >= '0' && c <= '9')
        return c - '0';
    if (c >= 'a' && c <= 'f')
        return c - 'a' + 10;
    if (c >= 'A' && c <= 'F')
        return c - 'A' + 10;
    return -1;
}

// Deterministic pseudo-random byte source, identical for both objects.
static uint64_t rng_state;
void get_random_bytes(void *buf, size_t len)
{
    uint8_t *p = buf;
    for (size_t i = 0; i < len; i++) {
        rng_state ^= rng_state << 13;
        rng_state ^= rng_state >> 7;
        rng_state ^= rng_state << 17;
        p[i] = (uint8_t)(rng_state & 0xff);
    }
}

typedef struct { uint8_t b[16]; } uuid_bytes;

// rust port symbols
extern const uuid_bytes guid_null;
extern const uuid_bytes uuid_null;
extern const uint8_t guid_index[16];
extern const uint8_t uuid_index[16];
extern void generate_random_uuid(uint8_t uuid[16]);
extern void generate_random_guid(uint8_t guid[16]);
extern void guid_gen(uuid_bytes *lu);
extern void uuid_gen(uuid_bytes *bu);
extern bool uuid_is_valid(const char *uuid);
extern int guid_parse(const char *uuid, uuid_bytes *u);
extern int uuid_parse(const char *uuid, uuid_bytes *u);

// oracle symbols (renamed by objcopy)
extern const uuid_bytes guid_null_oracle;
extern const uuid_bytes uuid_null_oracle;
extern const uint8_t guid_index_oracle[16];
extern const uint8_t uuid_index_oracle[16];
extern void generate_random_uuid_oracle(uint8_t uuid[16]);
extern void generate_random_guid_oracle(uint8_t guid[16]);
extern void guid_gen_oracle(uuid_bytes *lu);
extern void uuid_gen_oracle(uuid_bytes *bu);
extern bool uuid_is_valid_oracle(const char *uuid);
extern int guid_parse_oracle(const char *uuid, uuid_bytes *u);
extern int uuid_parse_oracle(const char *uuid, uuid_bytes *u);

static unsigned long long checks;
static unsigned long long failures;

static void check_int(const char *what, long long oracle, long long rust)
{
    checks++;
    if (oracle != rust) {
        failures++;
        if (failures < 30)
            printf("FAIL %s: oracle=%lld rust=%lld\n", what, oracle, rust);
    }
}

static void check_mem(const char *what, const void *oracle, const void *rust, size_t n)
{
    checks++;
    if (memcmp(oracle, rust, n) != 0) {
        failures++;
        if (failures < 30) {
            const unsigned char *a = oracle, *b = rust;
            printf("FAIL %s: memory differs:", what);
            for (size_t i = 0; i < n; i++)
                if (a[i] != b[i])
                    printf(" [%zu]%02x!=%02x", i, a[i], b[i]);
            printf("\n");
        }
    }
}

static const char valid_uuid[] = "01234567-89ab-cdef-0123-456789abcdef";
static const char valid_upper[] = "A5B6C7D8-E9F0-A1B2-C3D4-E5F60718293A";

int main(void)
{
    // 1. exported constant objects and index tables
    check_mem("guid_null", guid_null_oracle.b, guid_null.b, 16);
    check_mem("uuid_null", uuid_null_oracle.b, uuid_null.b, 16);
    check_mem("guid_index", guid_index_oracle, guid_index, 16);
    check_mem("uuid_index", uuid_index_oracle, uuid_index, 16);

    // 2. uuid_is_valid: valid strings, then every single-position mutation
    //    over a wide character class set, plus length variants
    static const char mutations[] = {
        '-', '0', '9', 'a', 'f', 'A', 'F', 'g', 'G', 'z', 'Z', '/', ':', '@',
        '`', ' ', '\t', '\0', (char)0x80, (char)0xff, '+', '_', 'x', 'X'
    };
    check_int("valid lower", uuid_is_valid_oracle(valid_uuid), uuid_is_valid(valid_uuid));
    check_int("valid upper", uuid_is_valid_oracle(valid_upper), uuid_is_valid(valid_upper));

    for (size_t pos = 0; pos < 36; pos++) {
        for (size_t mi = 0; mi < sizeof(mutations); mi++) {
            char s[40];
            memcpy(s, valid_uuid, 36);
            s[36] = '\0';
            s[pos] = mutations[mi];
            check_int("is_valid mutation", uuid_is_valid_oracle(s), uuid_is_valid(s));
        }
    }
    // strings with content past position 35 must be ignored (fixed 36 scan)
    {
        char s[44];
        memcpy(s, valid_uuid, 36);
        memcpy(s + 36, "zzzzzz", 7);
        check_int("is_valid trailing", uuid_is_valid_oracle(s), uuid_is_valid(s));
    }

    // 3. parse: valid strings byte-exact output; invalid strings return code
    //    and untouched output buffer (sentinel comparison)
    for (size_t variant = 0; variant < 2; variant++) {
        const char *src = variant ? valid_upper : valid_uuid;
        for (size_t pos = 0; pos < 37; pos++) {
            for (size_t mi = 0; mi < sizeof(mutations); mi++) {
                char s[40];
                memcpy(s, src, 36);
                s[36] = '\0';
                if (pos < 36)
                    s[pos] = mutations[mi];
                uuid_bytes o, r;
                memset(&o, 0x5a, sizeof(o));
                memset(&r, 0x5a, sizeof(r));
                int ro = uuid_parse_oracle(s, &o);
                int rr = uuid_parse(s, &r);
                checks++;
                if (ro != rr) {
                    failures++;
                    if (failures < 30)
                        printf("FAIL uuid_parse ret pos%zu mut%d: %d/%d\n", pos, (int)mi, ro, rr);
                }
                check_mem("uuid_parse bytes", o.b, r.b, 16);

                memset(&o, 0x5a, sizeof(o));
                memset(&r, 0x5a, sizeof(r));
                ro = guid_parse_oracle(s, &o);
                rr = guid_parse(s, &r);
                checks++;
                if (ro != rr) {
                    failures++;
                    if (failures < 30)
                        printf("FAIL guid_parse ret pos%zu mut%d: %d/%d\n", pos, (int)mi, ro, rr);
                }
                check_mem("guid_parse bytes", o.b, r.b, 16);
            }
        }
    }

    // 4. generation functions over a deterministic byte stream: output bytes
    //    and the version/variant nibble composition across many rounds
    rng_state = 0x9e3779b97f4a7c15ull;
    for (int round = 0; round < 64; round++) {
        uint8_t o[16], r[16];
        // force both objects through the same stream by resetting the state
        uint64_t save = rng_state;
        generate_random_uuid_oracle(o);
        rng_state = save;
        generate_random_uuid(r);
        check_mem("generate_random_uuid", o, r, 16);

        save = rng_state;
        generate_random_guid_oracle(o);
        rng_state = save;
        generate_random_guid(r);
        check_mem("generate_random_guid", o, r, 16);

        uuid_bytes uo, ur;
        save = rng_state;
        guid_gen_oracle(&uo);
        rng_state = save;
        guid_gen(&ur);
        check_mem("guid_gen", uo.b, ur.b, 16);

        save = rng_state;
        uuid_gen_oracle(&uo);
        rng_state = save;
        uuid_gen(&ur);
        check_mem("uuid_gen", uo.b, ur.b, 16);
    }

    printf("uuid differential: %llu checks, %llu failures\n", checks, failures);
    return failures ? 1 : 0;
}
