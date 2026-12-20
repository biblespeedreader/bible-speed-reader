/* Bible Speed Reader: stand-in for <endian.h> on macOS, which keeps these in <machine/endian.h>
 * and <libkern/OSByteOrder.h> instead. */
#pragma once
#include <machine/endian.h>
#include <libkern/OSByteOrder.h>
#define le16toh(x) OSSwapLittleToHostInt16(x)
#define le32toh(x) OSSwapLittleToHostInt32(x)
#define htole16(x) OSSwapHostToLittleInt16(x)
#define htole32(x) OSSwapHostToLittleInt32(x)
