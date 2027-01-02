/* Reference harness transcribed from Linux lib/crc/crc8.c for differential verification. */
#include <stdint.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>

#define CRC8_TABLE_SIZE 256

static void crc8_populate_msb(uint8_t table[CRC8_TABLE_SIZE], uint8_t polynomial)
{
    int i, j;
    const uint8_t msbit = 0x80;
    uint8_t t = msbit;

    table[0] = 0;
    for (i = 1; i < CRC8_TABLE_SIZE; i *= 2) {
        t = (t << 1) ^ (t & msbit ? polynomial : 0);
        for (j = 0; j < i; j++)
            table[i + j] = table[j] ^ t;
    }
}

static void crc8_populate_lsb(uint8_t table[CRC8_TABLE_SIZE], uint8_t polynomial)
{
    int i, j;
    uint8_t t = 1;

    table[0] = 0;
    for (i = (CRC8_TABLE_SIZE >> 1); i; i >>= 1) {
        t = (t >> 1) ^ (t & 1 ? polynomial : 0);
        for (j = 0; j < CRC8_TABLE_SIZE; j += 2 * i)
            table[i + j] = table[j] ^ t;
    }
}

static uint8_t crc8(const uint8_t table[CRC8_TABLE_SIZE], const uint8_t *pdata, size_t nbytes, uint8_t crc)
{
    while (nbytes-- > 0)
        crc = table[(crc ^ *pdata++) & 0xff];
    return crc;
}

static uint32_t next_random(uint32_t *state)
{
    uint32_t x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    return x;
}

static uint32_t fnv1a_table(const uint8_t table[CRC8_TABLE_SIZE])
{
    uint32_t hash = 0x811c9dc5u;
    for (size_t index = 0; index < CRC8_TABLE_SIZE; index++) {
        hash ^= table[index];
        hash *= 0x01000193u;
    }
    return hash;
}

static void print_table_digests(void)
{
    uint8_t table[CRC8_TABLE_SIZE];
    uint32_t msb_hash = 0x811c9dc5u;
    uint32_t lsb_hash = 0x811c9dc5u;

    for (unsigned polynomial = 0; polynomial < 256; polynomial++) {
        crc8_populate_msb(table, (uint8_t)polynomial);
        msb_hash ^= fnv1a_table(table);
        msb_hash *= 0x01000193u;
        crc8_populate_lsb(table, (uint8_t)polynomial);
        lsb_hash ^= fnv1a_table(table);
        lsb_hash *= 0x01000193u;
    }
    printf("tables,msb,%08x\n", msb_hash);
    printf("tables,lsb,%08x\n", lsb_hash);
}

int main(void)
{
    static const struct {
        uint8_t polynomial;
        int msb;
    } configurations[] = {{0xd5, 1}, {0xab, 0}};
    static const size_t lengths[] = {0, 1, 2, 17, 255, 1024};
    static const uint8_t initials[] = {0, 0xff, 0xa5};
    static const size_t fixed_lengths[] = {0, 1, 2, 3, 7, 17, 63, 255, 256, 257, 1024, 4095};
    uint8_t table[CRC8_TABLE_SIZE];
    uint8_t data[4096];

    for (size_t configuration = 0; configuration < 2; configuration++) {
        uint8_t polynomial = configurations[configuration].polynomial;
        int msb = configurations[configuration].msb;
        if (msb)
            crc8_populate_msb(table, polynomial);
        else
            crc8_populate_lsb(table, polynomial);
        for (size_t length_index = 0; length_index < sizeof(lengths) / sizeof(lengths[0]); length_index++) {
            size_t length = lengths[length_index];
            for (size_t index = 0; index < length; index++)
                data[index] = (uint8_t)(index * 37 + index / 3);
            for (size_t initial_index = 0; initial_index < sizeof(initials) / sizeof(initials[0]); initial_index++) {
                uint8_t initial = initials[initial_index];
                printf("%02x,%s,%zu,%02x,%02x\n", polynomial, msb ? "true" : "false", length, initial,
                       crc8(table, data, length, initial));
            }
        }
    }

    print_table_digests();

    for (uint32_t seed = 1; seed <= 48; seed++) {
        uint32_t rng = seed;
        uint8_t polynomial = (uint8_t)(next_random(&rng) & 0xff);
        int msb = (int)(next_random(&rng) & 1);
        size_t length = seed <= sizeof(fixed_lengths) / sizeof(fixed_lengths[0])
                            ? fixed_lengths[seed - 1]
                            : (size_t)(next_random(&rng) % 4096);
        uint8_t initial = (uint8_t)(next_random(&rng) & 0xff);
        for (size_t index = 0; index < length; index++)
            data[index] = (uint8_t)(next_random(&rng) & 0xff);

        if (msb)
            crc8_populate_msb(table, polynomial);
        else
            crc8_populate_lsb(table, polynomial);

        uint8_t oneshot = crc8(table, data, length, initial);
        uint8_t incremental = initial;
        size_t offset = 0;
        while (offset < length) {
            size_t chunk = 1 + (size_t)(next_random(&rng) % 64);
            size_t end = offset + chunk < length ? offset + chunk : length;
            incremental = crc8(table, data + offset, end - offset, incremental);
            offset = end;
        }
        printf("gen,%u,%02x,%s,%zu,%02x,%02x,%02x\n", seed, polynomial, msb ? "true" : "false", length,
               initial, oneshot, incremental);
    }
    return 0;
}
