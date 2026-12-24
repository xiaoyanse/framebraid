use super::{selection::*, *};
use std::path::PathBuf;

#[test]
#[ignore = "独立测试进程和显式CPU ORT/Identity；验证原生执行不依赖结果交付"]
fn native_success_is_observed_when_output_budget_rejects_delivery() {
    initialize(&PathBuf::from(std::env::var("AM_SDK_ORT_LIBRARY").unwrap())).unwrap();
    assert_eq!(
        runtime::observations().unwrap().executed_mask,
        0,
        "须以精确测试名在独立进程运行，不能复用其他测试的执行观察"
    );
    let path = PathBuf::from(std::env::var("AM_SDK_RAW_MODEL").unwrap());
    let cpu = BackendTarget {
        backend: 0,
        device_id: 0,
    };
    let policy = BackendSelectionPolicy {
        priority: vec![cpu],
        allow_fallback: false,
        budget_ms: 5000,
        device: None,
        cpu_idle_stop: false,
    };
    let mut model = Model::load_selected(ModelSource::Path(&path), None, &policy, 1).unwrap();
    assert_eq!(model.inputs.len(), 1);
    assert_eq!(model.inputs[0].name, "images");
    assert_eq!(model.inputs[0].dtype, 0);
    assert_eq!(model.inputs[0].shape, [1, 3, 2, 2]);
    let bytes: Vec<u8> = (0..12)
        .flat_map(|i| (i as f32 / 4.0).to_ne_bytes())
        .collect();
    let input = TensorData::new(model.inputs[0].clone(), &bytes).unwrap();
    assert_eq!(runtime::observations().unwrap().executed_mask, 0);
    // 公开兼容字段不是实际选择的可信来源。
    model.actual_backend = 2;
    assert_eq!(
        model.run(std::slice::from_ref(&input), 0).err().unwrap().0,
        "sdk.resourceExhausted"
    );
    for _ in 0..3 {
        let report = model.selection_report();
        assert_eq!(report.selected, Some(cpu));
        assert_eq!(report.native_runs, 1);
        assert_eq!(report.delivered_runs, 0);
        assert_eq!(report.native_failures, 0);
        assert_eq!(report.last_native_run_succeeded, Some(true));
        assert_eq!(report.attempts.len(), 1);
        assert_eq!(runtime::observations().unwrap().executed_mask, 1);
    }
    println!(
        "native-success-delivery-rejected {}",
        serde_json::to_string(model.selection_report()).unwrap()
    );
    // 下一次仅来自调用方显式调用，不自动重放失败交付的请求。
    let output = model.run(std::slice::from_ref(&input), 1024).unwrap();
    assert_eq!(output.len(), 1);
    assert_eq!(output[0].bytes(), bytes);
    assert_eq!(model.selection_report().native_runs, 2);
    assert_eq!(model.selection_report().delivered_runs, 1);
    assert_eq!(runtime::observations().unwrap().executed_mask, 1);
}

// 待设备：Jetson GPU 包（jetson-ai-lab jp6/cu126 ORT GPU aarch64 wheel 解包目录，
// AM_SDK_ORT_LIBRARY 指向其 libonnxruntime.so）——CUDA EP 必须在提供器列表内
// （装载自检，不能只看初始化成功），会话严格定向成功、actual_backend=2；同一
// 环境换成 CPU 包即既有用例的 CPU 包遮蔽臂。cuDNN 版本错配的提交失败映射读数
// 同在设备核对（若 ORT 静默回落 CPU 而提交不报错，属取错件未捕获，须登记）。
#[test]
#[ignore = "待设备：Jetson 真机 GPU 包 CUDA 会话与装载自检，不在容器/宿主冒充实测"]
fn cuda_gpu_package_session_self_check_on_device() {
    initialize(&PathBuf::from(std::env::var("AM_SDK_ORT_LIBRARY").unwrap())).unwrap();
    let path = PathBuf::from(std::env::var("AM_SDK_RAW_MODEL").unwrap());
    let cuda = BackendTarget {
        backend: 2,
        device_id: 0,
    };
    let policy = BackendSelectionPolicy {
        priority: vec![cuda],
        allow_fallback: false,
        budget_ms: 5000,
        device: None,
        cpu_idle_stop: false,
    };
    let model = Model::load_selected(ModelSource::Path(&path), None, &policy, 1).unwrap();
    assert_eq!(model.actual_backend, 2, "严格 CUDA 定向必须真落在 CUDA EP");
    assert!(!model.fallback);
}

#[test]
#[ignore = "显式CPU ORT和越界Gather合成模型；真实Run错误不自动重放"]
fn native_run_failure_is_reported_once_without_automatic_replay_or_model_switch() {
    initialize(&PathBuf::from(std::env::var("AM_SDK_ORT_LIBRARY").unwrap())).unwrap();
    let path = PathBuf::from(std::env::var("AM_SDK_BAD_RUN_MODEL").unwrap());
    let cpu = BackendTarget {
        backend: 0,
        device_id: 0,
    };
    let policy = BackendSelectionPolicy {
        priority: vec![cpu],
        allow_fallback: false,
        budget_ms: 5000,
        device: None,
        cpu_idle_stop: false,
    };
    let mut model = Model::load_selected(ModelSource::Path(&path), None, &policy, 1).unwrap();
    let input = TensorData::new(
        TensorInfo {
            name: "x".into(),
            dtype: 0,
            shape: vec![1],
        },
        &[0; 4],
    )
    .unwrap();
    assert_eq!(
        model.run(&[input], 1024).err().unwrap().0,
        "vision.inferenceFailed"
    );
    let report = model.selection_report();
    assert_eq!(report.native_failures, 1);
    assert_eq!(report.native_runs, 0);
    assert_eq!(report.delivered_runs, 0);
    assert_eq!(report.selected, Some(cpu));
    assert_eq!(report.attempts.len(), 1);
    assert_eq!(report.last_native_run_succeeded, Some(false));
    assert!(report.last_native_error_code.is_some());
    println!(
        "selected-native-failure {}",
        serde_json::to_string(report).unwrap()
    );
}

#[test]
#[ignore = "显式CPU ORT和隔离ONNX模型；不冒充加速EP验收"]
fn selected_models_prove_cpu_fallback_strict_and_execution_not_public_fields() {
    initialize(&PathBuf::from(std::env::var("AM_SDK_ORT_LIBRARY").unwrap())).unwrap();
    let path = PathBuf::from(std::env::var("AM_SDK_RAW_MODEL").unwrap());
    let cuda = BackendTarget {
        backend: 2,
        device_id: 0,
    };
    let cpu = BackendTarget {
        backend: 0,
        device_id: 0,
    };
    let mut policy = BackendSelectionPolicy {
        priority: vec![cuda, cpu],
        allow_fallback: true,
        budget_ms: 5000,
        device: None,
        cpu_idle_stop: false,
    };
    let mut model = Model::load_selected(ModelSource::Path(&path), None, &policy, 1).unwrap();
    assert_eq!(model.selection_report().selected, Some(cpu));
    assert_eq!(model.selection_report().attempts.len(), 2);
    assert_eq!(
        model.selection_report().attempts[0].stage,
        "compiled_provider",
        "本用例必须加载CPU-only运行库，不能拿已配CUDA环境冒充缺EP测试"
    );
    assert!(model.selection_report().model_accepted);
    assert_eq!(model.selection_report().native_runs, 0);
    assert!(model.fallback);
    // 旧公开兼容字段可修改，但不能借此将CPU真实执行登记成CUDA。
    model.actual_backend = 2;
    let input = TensorData::new(
        TensorInfo {
            name: "images".into(),
            dtype: 0,
            shape: vec![1, 3, 2, 2],
        },
        &[0; 48],
    )
    .unwrap();
    assert_eq!(
        model.run(std::slice::from_ref(&input), 1024).unwrap().len(),
        1
    );
    let report = model.selection_report();
    assert_eq!(report.selected, Some(cpu));
    assert_eq!(report.native_runs, 1);
    assert_eq!(report.delivered_runs, 1);
    assert_eq!(report.last_native_run_succeeded, Some(true));
    assert!(!report.placement_verified);
    let matrix = runtime::observations().unwrap();
    assert!(
        matrix.executed_mask & (1 << 2) == 0,
        "公开字段不能污染全局CUDA执行证据"
    );
    assert!(model.run(std::slice::from_ref(&input), 0).is_err());
    assert_eq!(model.selection_report().native_runs, 2);
    assert_eq!(model.selection_report().delivered_runs, 1);
    policy.allow_fallback = false;
    let failure = Model::load_selected(ModelSource::Path(&path), None, &policy, 1)
        .err()
        .unwrap();
    assert_eq!(failure.error.0, "vision.backendStrictUnavailable");
    assert_eq!(failure.report.attempts.len(), 1);
    policy.allow_fallback = true;
    policy.priority = vec![cuda];
    assert!(
        Model::load_selected(ModelSource::Path(&path), None, &policy, 1).is_err(),
        "未允许CPU不得添加CPU"
    );
    policy.priority = vec![cpu];
    let invalid = Model::load_selected(ModelSource::Memory(b"invalid ONNX"), None, &policy, 1)
        .err()
        .unwrap();
    assert_eq!(invalid.error.0, "vision.modelLoadFailed");
    assert!(!invalid.report.model_accepted);
    println!(
        "selected-backend-real {}",
        serde_json::to_string(model.selection_report()).unwrap()
    );
}

#[test]
#[ignore = "显式CPU ORT及隔离MatMul；当前候选两加载方式三轮，不是GPU性能测试"]
fn selection_single_cpu_preserves_bytes_and_quantifies_load_and_run_overhead() {
    use std::time::Instant;
    initialize(&PathBuf::from(std::env::var("AM_SDK_ORT_LIBRARY").unwrap())).unwrap();
    let path = PathBuf::from(std::env::var("AM_SDK_MATMUL_MODEL").unwrap());
    let policy = BackendSelectionPolicy {
        priority: vec![BackendTarget {
            backend: 0,
            device_id: 0,
        }],
        allow_fallback: false,
        budget_ms: 5000,
        device: None,
        cpu_idle_stop: false,
    };
    for round in 0..3 {
        let order = if round % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        };
        let mut expected = None;
        for selected in order {
            let start = Instant::now();
            let mut model = if selected {
                Model::load_selected(ModelSource::Path(&path), None, &policy, 1).unwrap()
            } else {
                Model::load(ModelSource::Path(&path), None, 0, true, 1).unwrap()
            };
            let load_us = start.elapsed().as_micros();
            let spec = &model.inputs[0];
            assert_eq!(spec.dtype, 0);
            let bytes: Vec<u8> = (0..byte_count(spec.dtype, &spec.shape).unwrap() / 4)
                .flat_map(|i| (((i % 31) as f32 - 15.0) / 16.0).to_ne_bytes())
                .collect();
            let input = TensorData::new(spec.clone(), &bytes).unwrap();
            let mut times = Vec::new();
            for n in -20..120 {
                let start = Instant::now();
                let output = model
                    .run(std::slice::from_ref(&input), 16 * 1024 * 1024)
                    .unwrap();
                let elapsed = start.elapsed().as_micros();
                if let Some(expected) = &expected {
                    assert_eq!(output[0].bytes(), expected);
                } else {
                    expected = Some(output[0].bytes().to_vec());
                }
                if n >= 0 {
                    times.push(elapsed);
                }
            }
            times.sort_unstable();
            println!("selection-quant {{\"round\":{round},\"selected_entry\":{selected},\"load_us\":{load_us},\"median_us\":{},\"p95_us\":{},\"total_us\":{},\"frames\":120,\"warmup\":20}}",
                times[times.len()/2],times[(times.len()*95).div_ceil(100)-1],times.iter().sum::<u128>());
        }
    }
}

#[test]
#[ignore = "显式CPU ORT与隔离IO边界模型；数量检查须先于不支持dtype的元数据复制"]
fn io_count_preflight_precedes_metadata_copy_and_accepts_the_boundary() {
    initialize(&PathBuf::from(std::env::var("AM_SDK_ORT_LIBRARY").unwrap())).unwrap();
    let directory = PathBuf::from(std::env::var("AM_SDK_IO_BOUNDARY_DIR").unwrap());
    for name in ["inputs33.onnx", "outputs33.onnx"] {
        let error = Model::load(ModelSource::Path(&directory.join(name)), None, 0, true, 1)
            .err()
            .unwrap();
        assert_eq!(
            error.0, "vision.ioUnsupported",
            "数量超限必须先拒绝，不应遍历到最后一个不支持dtype"
        );
    }
    let mut model = Model::load(
        ModelSource::Path(&directory.join("boundary32.onnx")),
        None,
        0,
        true,
        1,
    )
    .unwrap();
    assert_eq!(model.inputs.len(), 32);
    assert_eq!(model.outputs.len(), 32);
    let inputs = model
        .inputs
        .iter()
        .map(|info| TensorData::new(info.clone(), &7.0_f32.to_ne_bytes()).unwrap())
        .collect::<Vec<_>>();
    let outputs = model.run(&inputs, 4096).unwrap();
    assert_eq!(outputs.len(), 32);
    assert!(outputs
        .iter()
        .all(|output| output.bytes() == 7.0_f32.to_ne_bytes()));
    println!(
        "io_preflight rejected inputs33/outputs33 before unsupported dtype; boundary32 Run passed"
    );
}

#[test]
#[ignore = "需 DML 线 ORT（AM_SDK_ORT_LIBRARY 指向 ort-dml-124 的 onnxruntime.dll）+ 真实 ONNX（AM_SDK_RAW_MODEL）+ DML EP 可枚举；DML 进程专跑（运行库互斥）"]
fn directml_registration_failure_surfaces_instead_of_silent_cpu_session() {
    // F01 负控制：DML 可枚举、注册失败（越界 DXGI 序号）、CPU 会话可建——
    // session::create 必须在 EP 注册段报错。修复前 ort rc.13 默认
    // fail_silently 放行注册失败、回落 CPU 仍建出会话并返回 Ok（选中记录
    // 与实际执行后端失真），本用例在该形态下失败。
    initialize(&PathBuf::from(std::env::var("AM_SDK_ORT_LIBRARY").unwrap())).unwrap();
    // device_id 非 0 仅可由设备定向 selector 解析产生（policy 校验拒绝外部
    // 候选），故绕过 policy 直测 session::create 的注册行为。
    let ghost = device::dxgi_adapters()
        .expect("DXGI 枚举")
        .iter()
        .map(|adapter| adapter.index)
        .max()
        .unwrap()
        + 1000;
    let bytes = std::fs::read(std::env::var("AM_SDK_RAW_MODEL").unwrap()).unwrap();
    let failure = session::create(
        ModelSource::Memory(&bytes),
        &bytes,
        BackendTarget {
            backend: 3,
            device_id: ghost,
        },
        2,
        false,
        false,
        false,
    )
    .expect_err("DML 注册失败必须报错，不得静默建 CPU 会话记作 DML");
    assert_eq!(failure.error.0, "vision.backendStrictUnavailable");
    assert_eq!(
        failure.stage, "provider_registration",
        "失败必须发生在 EP 注册段；stage 偏离说明运行库/环境不符合本门前提"
    );
}
