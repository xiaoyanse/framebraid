#include "am_vision.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* 使用 RK3588 合成卷积和分类样本；错误路径也归还拥有的结果。 */
static int run_utf8(int argc, char **argv) {
  amv_context_t *ctx = NULL;
  amv_model_t *model = NULL;
  amv_result_t *result = NULL;
  amv_init_params_t init = {0};
  am_model_desc_t desc = {0};
  am_raw_preprocess_t prep = {0};
  am_frame_view_t frame = {0};
  am_pixel_view_t pixel = {0};
  am_image_input_t input = {0};
  am_infer_params_t params = {0};
  unsigned char rgb[192];
  uint64_t request = 0;
  uint32_t state = 0;
  int code = 1, close_code = 0;
  if (argc != 4) {
    fputs("Usage: probe RUNTIME MODEL GOLDEN\n", stderr);
    return 2;
  }
  init.struct_size = sizeof(init);
  init.abi_version = AM_ABI_VERSION;
  init.runtime_dirs_utf8 = (const char *const *)&argv[1];
  init.runtime_dir_count = 1;
  init.infer_threads = 2;
  code = amv_init(&init, &ctx);
  if (code != AM_OK)
    goto cleanup;
  if (getenv("TINY_BUDGET")) {
    am_limits_t limits = {sizeof(limits)};
    code = amv_get_limits(ctx, &limits);
    if (code)
      goto cleanup;
    limits.result_budget_bytes = 512;
    code = amv_set_limits(ctx, &limits);
    if (code)
      goto cleanup;
  }
  am_backend_policy_t backend = {sizeof(backend), AM_BACKEND_RKNN, 1};
  desc.backend = &backend;
  int classify = getenv("CLASSIFY") || strstr(argv[2], "class-") != NULL;
  desc.struct_size = sizeof(desc);
  desc.path_utf8 = argv[2];
  desc.load_mode = classify ? AM_LOAD_PROFILE : AM_LOAD_RAW;
  if (classify)
    desc.profile_id = "classify-yolo11n-prob-v1";
  if (getenv("MEMORY")) {
    static unsigned char bytes[1024 * 1024];
    FILE *src = fopen(argv[2], "rb");
    if (!src) {
      code = 1;
      goto cleanup;
    }
    size_t count = fread(bytes, 1, sizeof(bytes), src);
    fclose(src);
    if (!count || count == sizeof(bytes)) {
      code = 1;
      goto cleanup;
    }
    am_model_memory_desc_t mem = {sizeof(mem),    bytes,           count,
                                  desc.load_mode, desc.profile_id, &backend};
    code = amv_model_load_memory(ctx, &mem, &model);
    memset(bytes, 0, count);
  } else {
    code = amv_model_load(ctx, &desc, &model);
  }
  if (code) {
    am_error_info_t error = {sizeof(error)};
    if (!amv_get_last_error(ctx, &error) && error.source_utf8 &&
        error.message_utf8)
      fprintf(stderr, "%s %s\n", error.source_utf8, error.message_utf8);
  }
  if (code != AM_OK)
    goto cleanup;
  for (int i = 0; i < 192; i++)
    rgb[i] = classify ? 128 : (unsigned char)i;
  frame.struct_size = sizeof(frame);
  frame.width = 8;
  frame.height = 8;
  frame.format = AM_PF_RGB8;
  frame.plane_count = 1;
  frame.planes[0] = rgb;
  frame.strides[0] = 24;
  frame.plane_size_bytes[0] = sizeof(rgb);
  pixel.struct_size = sizeof(pixel);
  pixel.magic = AM_PIXEL_VIEW_MAGIC;
  pixel.view = &frame;
  input.struct_size = sizeof(input);
  input.kind = AM_IMG_PIXEL_VIEW;
  input.view = &pixel;
  prep.struct_size = sizeof(prep);
  prep.resize = AM_RESIZE_STRETCH;
  prep.target_w = 8;
  prep.target_h = 8;
  params.struct_size = sizeof(params);
  params.raw_preprocess = classify ? NULL : &prep;
  params.confidence_threshold = 0.25f;
  float ref[1000];
  FILE *f = fopen(argv[3], "rb");
  if (!f) {
    code = 1;
    goto cleanup;
  }
  size_t n = fread(ref, 4, 1000, f);
  fclose(f);
  if (n != (classify ? 1000 : 256)) {
    code = 1;
    goto cleanup;
  }
  for (int run = 0; run < 10; run++) {
    code = amv_infer_image_sync(model, &input, &params, &result, &request);
    if (code)
      goto cleanup;
    if (result->execution.actual != AM_BACKEND_RKNN) {
      code = 1;
      goto cleanup;
    }
    if (classify) {
      const am_classify_entry_t *entry = result->classify.entries;
      if (!result->classify.count || !entry) {
        code = 1;
        goto cleanup;
      }
      printf("run=%d top=%d prob=%g expected=%g\n", run, entry->class_id,
             entry->probability, ref[41]);
      if (entry->class_id != 41 || !entry->has_probability ||
          !isfinite(entry->probability) ||
          fabsf(entry->probability - ref[41]) > 0.03f) {
        code = 1;
        goto cleanup;
      }
    } else {
      if (result->raw_output_count != 1 ||
          result->raw_outputs[0].data_size != 1024) {
        code = 1;
        goto cleanup;
      }
      float data[256], max = 0;
      memcpy(data, result->raw_outputs[0].data, sizeof(data));
      for (int i = 0; i < 256; i++) {
        float diff = fabsf(data[i] - ref[i]);
        if (!isfinite(diff)) {
          code = 1;
          goto cleanup;
        }
        if (diff > max)
          max = diff;
      }
      printf("run=%d max_abs=%g first=%g expected=%g\n", run, max, data[0],
             ref[0]);
      if (max > (strstr(argv[2], "int8") ? 3.f : 0.25f)) {
        code = 1;
        goto cleanup;
      }
    }
    code = amv_result_ack(ctx, request);
    request = 0;
    if (code)
      goto cleanup;
    code = amv_result_release(result);
    result = NULL;
    if (code)
      goto cleanup;
  }
  am_backend_matrix_t m = {sizeof(m)};
  code = amv_query_backends(ctx, &m);
  if (code)
    goto cleanup;
#ifdef TEST_RKNN_STUB
  const int expect_device = 0;
#else
  const int expect_device = 1;
#endif
  if (m.row_count != 6 || m.rows[5].hw_detected != expect_device || !m.rows[5].deps_present ||
      !m.rows[5].provider_loadable || !m.rows[5].verified) {
    code = 1;
    goto cleanup;
  }
  code = amv_probe_inference_hardware(ctx, 1000);
  if (code)
    goto cleanup;
  char report[16384];
  uint64_t required;
  code =
      amv_get_inference_hardware_report(ctx, report, sizeof(report), &required);
  if (code)
    goto cleanup;
  const char *npu = strstr(report, "\"npu\"");
  if ((npu != NULL) != expect_device) {
    code = 1;
    goto cleanup;
  }
  printf("loaded=1 verified=1 %s\n", npu ? npu : "stub, no NPU");
cleanup:
  if (result != NULL) {
    close_code = amv_result_release(result);
    if (close_code != AM_OK)
      code = close_code;
  }
  if (request != 0 && ctx != NULL) {
    /* 同步截止后仍可能在运行；取消后由模型关闭完成屏障，不丢弃未知 ID。 */
    close_code = amv_request_cancel(ctx, request);
    if (code == AM_OK && close_code != AM_OK)
      code = close_code;
  }
  if (model != NULL) {
    close_code = amv_model_close(model, 5000, &state);
    if (close_code != AM_OK || state != AM_LIFECYCLE_CLOSED) {
      fputs("Model remains closing; do not destroy or unload\n", stderr);
      return 3;
    }
    close_code = amv_object_destroy(model);
    if (close_code != AM_OK)
      return 3;
  }
  if (ctx != NULL) {
    close_code = amv_shutdown(ctx, 5000, &state);
    if (close_code != AM_OK || state != AM_LIFECYCLE_CLOSED) {
      fputs("Context remains closing; do not destroy or unload\n", stderr);
      return 3;
    }
    close_code = amv_object_destroy(ctx);
    if (close_code != AM_OK)
      return 3;
  }
  if (code != AM_OK) {
    fprintf(stderr, "SDK operation failed: %d\n", code);
    return 1;
  }
  puts("C inference passed: RKNN, ack/release, close/destroy");
  return 0;
}

int main(int argc, char **argv) { return run_utf8(argc, argv); }
