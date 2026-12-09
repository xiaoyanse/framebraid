//! 假相机流源与 RTP 打包：仓内 H.264 样本经本仓 open_input 解封装为 NAL 单元，
//! 按 RFC 6184 打包（单 NALU / FU-A 分片）供 RTSP 交织发送。整文件 test-only
//! （声明处 test/testkit 特性门控）；样本解封装需要调用方已装载 FFmpeg 运行库。

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;

use super::h264::annexb::{
    is_idr_type, nalu_type, parse_parameter_sets, split_nalus, to_annexb, ParameterSets,
};
use super::rtsp::open_input;

const TIMESTAMP_STEP: u32 = 3000;
const MAX_FRAG_PAYLOAD: usize = 1200;
const RTP_SSRC: u32 = 0x5a5a_0001;

/// 从样本提取的合成流源：参数集 + 访问单元（NALU 载荷，无起始码）。
pub struct SampleSource {
    pub parameter_sets: ParameterSets,
    pub access_units: Vec<Vec<Vec<u8>>>,
    pub profile_level_id: String,
}

impl SampleSource {
    pub fn load(path: &std::path::Path, max_access_units: usize) -> Result<SampleSource, String> {
        let text = path.to_str().ok_or("样本路径含非法字节")?;
        let mut input =
            open_input(text, std::ptr::null()).map_err(|error| format!("样本打开失败: {error}"))?;
        let video = input.probe_video()?;
        let sets = parse_parameter_sets(&video.extradata);
        if sets.sps.is_empty() || sets.pps.is_empty() {
            return Err("样本 extradata 未提取到 SPS/PPS".into());
        }
        let mut access_units = Vec::new();
        let mut read_error = None;
        while access_units.len() < max_access_units {
            match input.read_video_packet(video.stream_index) {
                Ok(Some(packet)) => {
                    let Some(annexb) = to_annexb(&packet.data) else {
                        continue;
                    };
                    let nalus: Vec<Vec<u8>> = split_nalus(&annexb)
                        .into_iter()
                        .map(<[u8]>::to_vec)
                        .collect();
                    if !nalus.is_empty() {
                        access_units.push(nalus);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    read_error = Some(error);
                    break;
                }
            }
        }
        if access_units.is_empty() {
            return Err(format!(
                "样本未产出访问单元: {}",
                read_error.unwrap_or_else(|| "读包提前结束".into())
            ));
        }
        let profile_level_id = profile_level_id_hex(&sets.sps);
        Ok(SampleSource {
            parameter_sets: sets,
            access_units,
            profile_level_id,
        })
    }

    pub fn sprop_parameter_sets(&self) -> String {
        format!(
            "{},{}",
            STANDARD.encode(&self.parameter_sets.sps),
            STANDARD.encode(&self.parameter_sets.pps)
        )
    }

    pub fn len(&self) -> usize {
        self.access_units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.access_units.is_empty()
    }

    /// 取第 index 个访问单元；IDR 单元前置 SPS/PPS（解码器可从任一循环位置起解）。
    pub fn access_unit_with_parameter_sets(&self, index: usize) -> Vec<Vec<u8>> {
        let nalus = &self.access_units[index % self.access_units.len()];
        let mut au = Vec::with_capacity(nalus.len() + 2);
        if nalus
            .iter()
            .any(|nalu| nalu_type(nalu).is_some_and(is_idr_type))
        {
            au.push(self.parameter_sets.sps.clone());
            au.push(self.parameter_sets.pps.clone());
        }
        au.extend(nalus.iter().cloned());
        au
    }
}

fn profile_level_id_hex(sps: &[u8]) -> String {
    if sps.len() < 4 {
        return "42e01f".into();
    }
    format!("{:02x}{:02x}{:02x}", sps[1], sps[2], sps[3])
}

/// RFC 6184 打包器：序列号逐包递增，时间戳按访问单元推进。
pub struct RtpPacker {
    seq: u16,
    timestamp: u32,
    payload_type: u8,
}

impl RtpPacker {
    pub fn new(payload_type: u8) -> Self {
        Self {
            seq: 0x2222,
            timestamp: 0,
            payload_type,
        }
    }

    /// 打包一个访问单元并推进时间戳；AU 末包置 marker 位。
    pub fn pack_access_unit(&mut self, nalus: &[Vec<u8>]) -> Vec<Vec<u8>> {
        self.timestamp = self.timestamp.wrapping_add(TIMESTAMP_STEP);
        let groups: Vec<Vec<Vec<u8>>> = nalus.iter().map(|nalu| self.pack_nalu(nalu)).collect();
        let total: usize = groups.iter().map(Vec::len).sum();
        let mut packets = Vec::with_capacity(total);
        let mut sent = 0usize;
        for group in groups {
            for payload in group {
                sent += 1;
                packets.push(self.rtp_packet(sent == total, payload));
            }
        }
        packets
    }

    fn pack_nalu(&self, nalu: &[u8]) -> Vec<Vec<u8>> {
        if nalu.len() <= MAX_FRAG_PAYLOAD {
            return vec![nalu.to_vec()];
        }
        let indicator = (nalu[0] & 0xe0) | 28;
        let nal_type = nalu[0] & 0x1f;
        let payload = &nalu[1..];
        let mut fragments = Vec::new();
        let mut cursor = 0usize;
        while cursor < payload.len() {
            let end = (cursor + MAX_FRAG_PAYLOAD).min(payload.len());
            let mut fragment = Vec::with_capacity(end - cursor + 2);
            fragment.push(indicator);
            fragment.push(
                (u8::from(cursor == 0) << 7) | (u8::from(end == payload.len()) << 6) | nal_type,
            );
            fragment.extend_from_slice(&payload[cursor..end]);
            fragments.push(fragment);
            cursor = end;
        }
        fragments
    }

    fn rtp_packet(&mut self, marker: bool, payload: Vec<u8>) -> Vec<u8> {
        let mut packet = Vec::with_capacity(12 + payload.len());
        packet.push(0x80);
        packet.push(self.payload_type | (u8::from(marker) << 7));
        packet.extend_from_slice(&self.seq.to_be_bytes());
        packet.extend_from_slice(&self.timestamp.to_be_bytes());
        packet.extend_from_slice(&RTP_SSRC.to_be_bytes());
        packet.extend_from_slice(&payload);
        self.seq = self.seq.wrapping_add(1);
        packet
    }
}

/// RTSP interleaved 帧：`$` + 通道 + 长度（大端）+ RTP 包。
pub fn interleaved_frame(channel: u8, packet: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(4 + packet.len());
    frame.push(b'$');
    frame.push(channel);
    frame.extend_from_slice(&(packet.len() as u16).to_be_bytes());
    frame.extend_from_slice(packet);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_nalu_packed_as_single_packet_with_marker() {
        let mut packer = RtpPacker::new(96);
        let packets = packer.pack_access_unit(&[vec![0x65, 1, 2, 3]]);
        assert_eq!(packets.len(), 1);
        let bytes = &packets[0];
        assert_eq!(bytes[0], 0x80);
        assert_eq!(bytes[1] >> 7, 1);
        assert_eq!(bytes[1] & 0x7f, 96);
        assert_eq!(&bytes[12..], &[0x65, 1, 2, 3]);
    }

    #[test]
    fn large_nalu_fragmented_as_fu_a_with_start_end_bits() {
        let mut packer = RtpPacker::new(96);
        let big: Vec<u8> = std::iter::once(0x65u8)
            .chain((0..3000u32).map(|i| (i % 251) as u8))
            .collect();
        let packets = packer.pack_access_unit(&[big]);
        assert!(packets.len() >= 3);
        let first = &packets[0];
        assert_eq!(first[12], 0x60 | 28);
        assert_eq!(first[13] >> 7, 1);
        assert_eq!(first[13] & 0x1f, 5);
        let last = packets.last().unwrap();
        assert_eq!((last[13] >> 6) & 1, 1);
        assert_eq!(last[1] >> 7, 1);
    }

    #[test]
    fn interleaved_frame_carries_channel_and_length() {
        let wire = interleaved_frame(0, &[1, 2, 3]);
        assert_eq!(&wire[..4], &[b'$', 0, 0, 3]);
        assert_eq!(&wire[4..], &[1, 2, 3]);
    }
}
