use anyhow::{Result, Context};
use std::path::Path;

pub trait NeuralPredictor {
    fn predict_next(&mut self, left_ctx: &[u8], right_ctx: &[u8]) -> [f32; 256];
    fn cross_entropy(&mut self, left_ctx: &[u8], right_ctx: &[u8], true_symbol: u8) -> f32;
}

pub struct UniformPredictor;

impl NeuralPredictor for UniformPredictor {
    fn predict_next(&mut self, _left_ctx: &[u8], _right_ctx: &[u8]) -> [f32; 256] {
        let mut p = [0.0f32; 256];
        for i in 0..256 { p[i] = 1.0 / 256.0; }
        p
    }
    
    fn cross_entropy(&mut self, _left_ctx: &[u8], _right_ctx: &[u8], _true_symbol: u8) -> f32 {
        8.0 // log2(256)
    }
}

/// ONNX-based neural predictor (placeholder - requires onnxruntime-rs)
pub struct OnnxPredictor {
    // TODO: Add ONNX Runtime session when onnxruntime-rs is integrated
    // session: ort::Session,
    model_path: String,
    enabled: bool,
}

impl OnnxPredictor {
    pub fn new(model_path: impl AsRef<Path>) -> Result<Self> {
        let path = model_path.as_ref().to_string_lossy().to_string();
        // TODO: Load ONNX model when onnxruntime-rs is available
        // let session = ort::Session::builder()?.commit_from_file(path)?;
        
        Ok(Self {
            model_path: path,
            enabled: false, // Disable until ONNX Runtime is integrated
        })
    }
    
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl NeuralPredictor for OnnxPredictor {
    fn predict_next(&mut self, _left_ctx: &[u8], _right_ctx: &[u8]) -> [f32; 256] {
        if !self.enabled {
            // Fallback to uniform if not enabled
            let mut p = [0.0f32; 256];
            for i in 0..256 { p[i] = 1.0 / 256.0; }
            return p;
        }
        
        // TODO: Implement ONNX inference
        // 1. Prepare input tensor from left_ctx + right_ctx
        // 2. Run inference
        // 3. Extract logits and convert to probabilities
        
        // Placeholder: return uniform distribution
        let mut p = [0.0f32; 256];
        for i in 0..256 { p[i] = 1.0 / 256.0; }
        p
    }
    
    fn cross_entropy(&mut self, left_ctx: &[u8], right_ctx: &[u8], true_symbol: u8) -> f32 {
        let probs = self.predict_next(left_ctx, right_ctx);
        let p = probs[true_symbol as usize].max(1e-10);
        -p.ln() / std::f32::consts::LN_2
    }
}

/// Neural predictor with fallback
pub enum NeuralPredictorType {
    Uniform(UniformPredictor),
    Onnx(OnnxPredictor),
}

impl NeuralPredictorType {
    pub fn new_onnx(model_path: impl AsRef<Path>) -> Result<Self> {
        Ok(Self::Onnx(OnnxPredictor::new(model_path)?))
    }
    
    pub fn new_uniform() -> Self {
        Self::Uniform(UniformPredictor)
    }
}

impl NeuralPredictor for NeuralPredictorType {
    fn predict_next(&mut self, left_ctx: &[u8], right_ctx: &[u8]) -> [f32; 256] {
        match self {
            Self::Uniform(p) => p.predict_next(left_ctx, right_ctx),
            Self::Onnx(p) => p.predict_next(left_ctx, right_ctx),
        }
    }
    
    fn cross_entropy(&mut self, left_ctx: &[u8], right_ctx: &[u8], true_symbol: u8) -> f32 {
        match self {
            Self::Uniform(p) => p.cross_entropy(left_ctx, right_ctx, true_symbol),
            Self::Onnx(p) => p.cross_entropy(left_ctx, right_ctx, true_symbol),
        }
    }
}

/// Heuristic to decide between neural and PPM models
pub fn should_use_neural(neural_ce: f32, ppm_ce: f32, threshold: f32) -> bool {
    // Use neural if it provides significant cross-entropy reduction
    neural_ce < ppm_ce - threshold
}
