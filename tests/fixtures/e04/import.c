#ifdef OPTIONAL
__attribute__((weak))
#endif
extern int IMPORT_SYMBOL(void);
int entry(void) { return IMPORT_SYMBOL(); }
