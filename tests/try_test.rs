mod common;

#[test]
fn parse_tries() {
    let Some(d) = common::sample_dex() else {
        return;
    };
    let mut methods_with_tries = 0usize;
    for cd in &d.class_defs {
        let Some(cdata) = &cd.class_data else {
            continue;
        };
        for m in cdata
            .direct_methods
            .iter()
            .chain(cdata.virtual_methods.iter())
        {
            if let Some(code) = &m.code {
                if !code.tries.is_empty() {
                    methods_with_tries += 1;
                }
            }
        }
    }
    assert!(methods_with_tries > 0, "expected methods with try blocks");
}
