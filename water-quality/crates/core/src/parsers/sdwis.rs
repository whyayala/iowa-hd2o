use crate::types::SdwisViolation;
use super::ParseError;

/// Known SDWIS contaminant codes and their human-readable names.
fn contaminant_name(code: &str) -> &str {
    match code {
        "1040" => "Nitrate",
        "1038" => "Nitrite",
        "1041" => "Nitrate-Nitrite",
        "0200" => "Total Trihalomethanes (TTHM)",
        "0800" => "Combined Radium (226+228)",
        "1024" => "Gross Alpha (excl. radon & uranium)",
        "PB90" => "Lead (90th percentile)",
        "CU90" => "Copper (90th percentile)",
        "0100" => "Total Coliform",
        "0300" => "Haloacetic Acids (HAA5)",
        "0400" => "Fluoride",
        "0500" => "Barium",
        "0999" => "Turbidity",
        _ => "Unknown",
    }
}

/// Parse SDWIS violation XML from EPA Envirofacts.
///
/// The XML has structure:
/// ```xml
/// <violationList>
///   <violation>
///     <PWSID>IA7727031</PWSID>
///     <CONTAMINANT_CODE>0200</CONTAMINANT_CODE>
///     <VIOLATION_CODE>41</VIOLATION_CODE>
///     <VIOLATION_CATEGORY_CODE>TT</VIOLATION_CATEGORY_CODE>
///     <IS_HEALTH_BASED_IND>Y</IS_HEALTH_BASED_IND>
///     <COMPL_PER_BEGIN_DATE>2017-05-01 00:00:00</COMPL_PER_BEGIN_DATE>
///     <COMPL_PER_END_DATE>2017-05-31 00:00:00</COMPL_PER_END_DATE>
///     ...
///   </violation>
/// </violationList>
/// ```
pub fn parse_sdwis_violations_xml(raw: &str, pws_name: &str) -> Result<Vec<SdwisViolation>, ParseError> {
    let mut violations = Vec::new();

    // Simple XML parsing without pulling in a full XML crate.
    // The Envirofacts XML is flat and predictable.
    for block in raw.split("<violation>").skip(1) {
        let end = block.find("</violation>").unwrap_or(block.len());
        let block = &block[..end];

        let get = |tag: &str| -> String {
            let open = format!("<{tag}>");
            let close = format!("</{tag}>");
            block
                .find(&open)
                .and_then(|start| {
                    let val_start = start + open.len();
                    block[val_start..].find(&close).map(|end| {
                        block[val_start..val_start + end].trim().to_string()
                    })
                })
                .unwrap_or_default()
        };

        let pwsid = get("PWSID");
        let contaminant_code = get("CONTAMINANT_CODE");
        let violation_code = get("VIOLATION_CODE");
        let violation_category = get("VIOLATION_CATEGORY_CODE");
        let is_health_based_str = get("IS_HEALTH_BASED_IND");
        let begin = get("COMPL_PER_BEGIN_DATE");
        let end_date = get("COMPL_PER_END_DATE");

        // Truncate datetime to just date
        let begin = begin.split(' ').next().unwrap_or("").to_string();
        let end_date = end_date.split(' ').next().unwrap_or("").to_string();

        let name = contaminant_name(&contaminant_code).to_string();

        violations.push(SdwisViolation {
            pwsid,
            pws_name: pws_name.to_string(),
            contaminant_code,
            contaminant_name: name,
            violation_code,
            violation_category,
            compliance_begin: begin,
            compliance_end: end_date,
            is_health_based: is_health_based_str == "Y",
        });
    }

    // Deduplicate — SDWIS often returns duplicate rows for the same violation
    // with slightly different population counts
    violations.dedup_by(|a, b| {
        a.pwsid == b.pwsid
            && a.contaminant_code == b.contaminant_code
            && a.violation_code == b.violation_code
            && a.compliance_begin == b.compliance_begin
    });

    Ok(violations)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<violationList>
  <violation>
    <PWSID>IA7727031</PWSID>
    <VIOLATION_ID>154217</VIOLATION_ID>
    <CONTAMINANT_CODE>0200</CONTAMINANT_CODE>
    <VIOLATION_CODE>41</VIOLATION_CODE>
    <VIOLATION_CATEGORY_CODE>TT</VIOLATION_CATEGORY_CODE>
    <IS_HEALTH_BASED_IND>Y</IS_HEALTH_BASED_IND>
    <COMPL_PER_BEGIN_DATE>2017-05-01 00:00:00</COMPL_PER_BEGIN_DATE>
    <COMPL_PER_END_DATE>2017-05-31 00:00:00</COMPL_PER_END_DATE>
  </violation>
  <violation>
    <PWSID>IA7727031</PWSID>
    <VIOLATION_ID>49619</VIOLATION_ID>
    <CONTAMINANT_CODE>1024</CONTAMINANT_CODE>
    <VIOLATION_CODE>03</VIOLATION_CODE>
    <VIOLATION_CATEGORY_CODE>MR</VIOLATION_CATEGORY_CODE>
    <IS_HEALTH_BASED_IND>N</IS_HEALTH_BASED_IND>
    <COMPL_PER_BEGIN_DATE>2009-10-01 00:00:00</COMPL_PER_BEGIN_DATE>
    <COMPL_PER_END_DATE>2018-09-30 00:00:00</COMPL_PER_END_DATE>
  </violation>
</violationList>"#;

    #[test]
    fn test_parse_violations() {
        let violations = parse_sdwis_violations_xml(SAMPLE_XML, "DES MOINES WATER WORKS").unwrap();
        assert_eq!(violations.len(), 2);
        assert_eq!(violations[0].pwsid, "IA7727031");
        assert_eq!(violations[0].contaminant_name, "Total Trihalomethanes (TTHM)");
        assert_eq!(violations[0].compliance_begin, "2017-05-01");
        assert!(violations[0].is_health_based);
        assert_eq!(violations[1].contaminant_name, "Gross Alpha (excl. radon & uranium)");
        assert!(!violations[1].is_health_based);
    }

    #[test]
    fn test_empty_xml() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?><violationList /></ "#;
        let violations = parse_sdwis_violations_xml(xml, "TEST").unwrap();
        assert!(violations.is_empty());
    }
}
