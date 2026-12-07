#include "am_camera.h"
#include "am_vision.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char** argv) {
  amc_context_t* camera = NULL;
  amv_context_t* vision = NULL;
  amc_init_params_t cp = {0};
  amv_init_params_t vp = {0};
  am_version_info_t version = {0};
  amc_capability_t cap = {0};
  am_init_error_t failure = {0};
  am_limits_t limits = {0};
  am_queue_policy_t queue = {0};
  uint32_t state = 0;
  if (argc > 2) {
    fprintf(stderr, "usage: lifecycle [ONNX_RUNTIME_DIRECTORY]\n");
    return 2;
  }
  version.struct_size = sizeof(version);
  assert(amc_get_abi_version() == AM_ABI_VERSION);
  assert(amv_get_abi_version() == AM_ABI_VERSION);
  assert(amc_get_version_info(&version) == AM_OK);
  assert(version.abi_major == AM_ABI_VERSION >> 16);
  assert(strcmp(amc_status_name(AM_ERR_SDK_INTERNAL_ERROR), "sdk.internalError") == 0);
  cp.struct_size = sizeof(cp);
  cp.abi_version = AM_ABI_VERSION;
  vp.struct_size = sizeof(vp);
  vp.abi_version = AM_ABI_VERSION;
  if (argc == 2) {
    /* 运行库目录模式不带共享帧标志，各平台行为一致。 */
    vp.runtime_dirs_utf8 = (const char* const*)&argv[1];
    vp.runtime_dir_count = 1;
  } else {
    /* 仅共享帧模式不要求推理运行库；非 Windows x64 平台按合同返回不支持。 */
    vp.feature_flags = AM_INIT_SHARED_FRAMES;
  }
  assert(amc_init(&cp, &camera) == AM_OK);
  am_status_t init_status = amv_init(&vp, &vision);
  if (argc == 1 && init_status == AM_ERR_SDK_NOT_SUPPORTED) {
    failure.struct_size = sizeof(failure);
    assert(amv_get_init_error(&failure) == AM_OK);
    assert(failure.code == AM_ERR_SDK_NOT_SUPPORTED);
    printf("vision init failed: code=%u message=%s\n", (unsigned)failure.code, failure.message);
    printf("本平台没有共享帧池；把 ONNX Runtime 目录作为第一个参数传入可跑完整的生命周期检查\n");
    assert(amc_shutdown(camera, 0, &state) == AM_OK);
    assert(state == AM_LIFECYCLE_CLOSED);
    assert(amc_object_destroy(camera) == AM_OK);
    return 3;
  }
  assert(init_status == AM_OK);
  assert(amv_object_query_state(camera, &state) == AM_ERR_SDK_HANDLE_INVALID);
  cap.struct_size = sizeof(cap);
  assert(amc_query_capability(camera, &cap) == AM_OK);
  /* 掩码须随 am_sdk_types.h 能力位定义同步演进；此处核当前公开全集。 */
  assert((cap.feature_bits & ~(AMC_CAP_ENCODED_H264 | AMC_CAP_ENCODED_H265 |
      AMC_CAP_DECODE_H264 | AMC_CAP_DECODE_H265 | AMC_CAP_DECODE_MJPEG |
      AMC_CAP_DECODER_STANDALONE | AMC_CAP_CAPTURE_ISAPI | AMC_CAP_CAPTURE_CONTINUOUS |
      AMC_CAP_PUSH | AMC_CAP_PULL | AMC_CAP_REUSE | AMC_CAP_SCALE |
      AMC_CAP_BSF_ANNEXB | AMC_CAP_BSF_LENGTH_PREFIX | AMC_CAP_SHARED_FRAME_POOL |
      AMC_CAP_WORKER_BUDGET)) == 0);
  queue.struct_size = sizeof(queue);
  assert(amc_get_queue_policy(camera, AM_Q_ENCODED_STREAM, &queue) == AM_OK);
  assert(queue.max_items == 36);
  queue.max_items = 10;
  assert(amc_set_queue_policy(camera, AM_Q_ENCODED_STREAM, &queue) == AM_OK);
  queue.max_items = 11;
  assert(amc_set_queue_policy(camera, AM_Q_ENCODED_STREAM, &queue) == AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
  assert(amv_get_queue_policy(vision, AM_Q_ENCODED_STREAM, &queue) == AM_ERR_SDK_NOT_SUPPORTED);
  limits.struct_size = sizeof(limits);
  assert(amc_get_limits(camera, &limits) == AM_OK);
  assert(limits.max_sources == 16);
  limits.max_sources = 0;
  assert(amc_set_limits(camera, &limits) == AM_OK);
  limits.max_sources = 1;
  assert(amc_set_limits(camera, &limits) == AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
  assert(amc_shutdown(camera, 0, &state) == AM_OK);
  assert(state == AM_LIFECYCLE_CLOSED);
  assert(amc_shutdown(camera, 0, &state) == AM_OK);
  assert(amc_set_limits(camera, &limits) == AM_ERR_SDK_HANDLE_CLOSED);
  assert(amc_object_destroy(camera) == AM_OK);
  assert(amv_shutdown(vision, 0, &state) == AM_OK);
  assert(amv_object_destroy(vision) == AM_OK);
  cp.abi_version = 0;
  assert(amc_init(&cp, &camera) == AM_ERR_SDK_ABI_UNSUPPORTED);
  assert(camera == NULL);
  failure.struct_size = sizeof(failure);
  assert(amc_get_init_error(&failure) == AM_OK);
  assert(failure.code == AM_ERR_SDK_ABI_UNSUPPORTED);
  assert(failure.message[0] != '\0');
  printf("abi unsupported message: %s\n", failure.message);
  assert(amv_get_init_error(&failure) == AM_OK);
  assert(failure.code == AM_OK);
  if (argc == 2) {
    puts("native lifecycle passed (runtime): separate DLL domains, limits, close/destroy, init errors");
  } else {
    puts("native lifecycle passed (shared frames only): separate DLL domains, limits, close/destroy, init errors");
  }
  return 0;
}
