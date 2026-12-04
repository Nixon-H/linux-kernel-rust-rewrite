/* Reference harness transcribed from Linux lib/crc/crc8.c for differential verification. */
#include <stdint.h>
#include <stdio.h>
#include <stddef.h>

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

int main(void)
{
    static const struct {
        uint8_t polynomial;
        int msb;
    } configurations[] = {{0xd5, 1}, {0xab, 0}};
    static const size_t lengths[] = {0, 1, 2, 17, 255, 1024};
    static const uint8_t initials[] = {0, 0xff, 0xa5};
    uint8_t table[CRC8_TABLE_SIZE];
    uint8_t data[1024];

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
    return 0;
}
