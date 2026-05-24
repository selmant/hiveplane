use kube::CustomResourceExt;

fn main() {
    let crds = [
        serde_json::to_string(&hiveplane_core::Agent::crd()).unwrap(),
        serde_json::to_string(&hiveplane_core::AgentTask::crd()).unwrap(),
    ];

    for (i, crd) in crds.iter().enumerate() {
        if i > 0 {
            println!("---");
        }
        let value: serde_json::Value = serde_json::from_str(crd).unwrap();
        println!("{}", serde_json::to_string_pretty(&value).unwrap());
    }
}
