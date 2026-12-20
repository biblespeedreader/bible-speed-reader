/* WASI (the website's reader, bsr-webvoice) has no temporary files. eSpeak NG only asks for one
   to play a "sound icon", which the reader never uses, so there is never a name to give. */
#include <stdio.h>
char *tmpnam(char *s) { (void)s; return NULL; }
