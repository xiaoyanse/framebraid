/* 主版本不符夹具：五个组件共用；avutil 报主版本 58（装载器要求 61）。无 CRT、无全局状态。 */
#if defined(_WIN32)
#define AM_DIAG_EXPORT __declspec(dllexport)
#else
#define AM_DIAG_EXPORT __attribute__((visibility("default")))
#endif
AM_DIAG_EXPORT unsigned int avutil_version(void) { return 58u << 16; }
AM_DIAG_EXPORT unsigned int swresample_version(void) { return 7u << 16; }
AM_DIAG_EXPORT unsigned int swscale_version(void) { return 10u << 16; }
AM_DIAG_EXPORT unsigned int avcodec_version(void) { return 63u << 16; }
AM_DIAG_EXPORT unsigned int avformat_version(void) { return 63u << 16; }
