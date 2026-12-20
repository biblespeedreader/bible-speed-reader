/* Bible Speed Reader: stand-in for POSIX <strings.h> on Windows. */
#pragma once
#include <string.h>
#define strcasecmp _stricmp
#define strncasecmp _strnicmp
