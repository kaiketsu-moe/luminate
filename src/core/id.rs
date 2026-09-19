pub type NodeId = String;

pub fn generate_id(prefix: &str, index: usize) -> NodeId {
    format!("{}_{}", prefix, index)
}
