use super::book_i18n::BookI18n;

// ---------------------------------------------------------------------------
// Text formatting utilities
// ---------------------------------------------------------------------------

#[allow(clippy::literal_string_with_formatting_args)]
pub(super) fn generation_name(lx: &BookI18n, generation: i32) -> String {
    match lx.lang {
        "es" => match generation {
            -7 => "Seventh great-grandparents".to_string(),
            -6 => "Sextos abuelos".to_string(),
            -5 => "Quintos abuelos".to_string(),
            -4 => "Tatarabuelos".to_string(),
            -3 => "Bisabuelos".to_string(),
            -2 => "Abuelos".to_string(),
            -1 => "Padres".to_string(),
            0 => "Root person".to_string(),
            1 => "Hijos".to_string(),
            2 => "Nietos".to_string(),
            3 => "Bisnietos".to_string(),
            4 => "Tataranietos".to_string(),
            5 => "Quintos nietos".to_string(),
            n if n < 0 => lx.gen_name_default_anc.replace("{n}", &n.abs().to_string()),
            n => lx.gen_name_default_desc.replace("{n}", &n.to_string()),
        },
        _ => match generation {
            -7 => "7th great-grandparents".to_string(),
            -6 => "6th great-grandparents".to_string(),
            -5 => "5th great-grandparents".to_string(),
            -4 => "4th great-grandparents".to_string(),
            -3 => "Great-great-grandparents".to_string(),
            -2 => "Grandparents".to_string(),
            -1 => "Parents".to_string(),
            0 => "Root person".to_string(),
            1 => "Children".to_string(),
            2 => "Grandchildren".to_string(),
            3 => "Great-grandchildren".to_string(),
            4 => "2nd great-grandchildren".to_string(),
            5 => "3rd great-grandchildren".to_string(),
            n if n < 0 => lx.gen_name_default_anc.replace("{n}", &n.abs().to_string()),
            n => lx.gen_name_default_desc.replace("{n}", &n.to_string()),
        },
    }
}

pub(super) fn fact_label(lx: &BookI18n, raw: &str) -> String {
    match lx.lang {
        "es" => match raw {
            "birth" => "Nacimiento".to_string(),
            "Birth" => "Nacimiento".to_string(),
            "death" => "Fallecimiento".to_string(),
            "Death" => "Fallecimiento".to_string(),
            "burial" => "Entierro".to_string(),
            "Burial" => "Entierro".to_string(),
            "christening" => "Bautismo".to_string(),
            "Christening" => "Bautismo".to_string(),
            "occupation" => "Ocupación".to_string(),
            "Occupation" => "Ocupación".to_string(),
            "residence" => "Residencia".to_string(),
            "Residence" => "Residencia".to_string(),
            "immigration" => "Inmigración".to_string(),
            "Immigration" => "Inmigración".to_string(),
            "emigration" => "Emigración".to_string(),
            "Emigration" => "Emigración".to_string(),
            "religion" => "Religión".to_string(),
            "Ethnicity" => "Etnia".to_string(),
            "Religion" => "Religión".to_string(),
            "NationalId" => "ID nacional".to_string(),
            "LifeSketch" => "Boceto de vida".to_string(),
            "Affiliation" => "Afiliación".to_string(),
            "marriage" => "Matrimonio".to_string(),
            "Marriage" => "Matrimonio".to_string(),
            "divorce" => "Divorcio".to_string(),
            "Divorce" => "Divorcio".to_string(),
            "military" => "Servicio militar".to_string(),
            "Military" => "Servicio militar".to_string(),
            "education" => "Educación".to_string(),
            "Education" => "Educación".to_string(),
            "Graduation" => "Graduación".to_string(),
            "Event" => "Evento".to_string(),
            _ => raw.to_string(),
        },
        _ => match raw {
            "birth" => "Birth".to_string(),
            "Birth" => "Birth".to_string(),
            "death" => "Death".to_string(),
            "Death" => "Death".to_string(),
            "burial" => "Burial".to_string(),
            "Burial" => "Burial".to_string(),
            "christening" => "Christening".to_string(),
            "Christening" => "Christening".to_string(),
            "occupation" => "Occupation".to_string(),
            "Occupation" => "Occupation".to_string(),
            "residence" => "Residence".to_string(),
            "Residence" => "Residence".to_string(),
            "immigration" => "Immigration".to_string(),
            "Immigration" => "Immigration".to_string(),
            "emigration" => "Emigration".to_string(),
            "Emigration" => "Emigration".to_string(),
            "Ethnicity" => "Ethnicity".to_string(),
            "religion" => "Religion".to_string(),
            "Religion" => "Religion".to_string(),
            "NationalId" => "National ID".to_string(),
            "LifeSketch" => "Life sketch".to_string(),
            "Affiliation" => "Affiliation".to_string(),
            "marriage" => "Marriage".to_string(),
            "Marriage" => "Marriage".to_string(),
            "divorce" => "Divorce".to_string(),
            "Divorce" => "Divorce".to_string(),
            "military" => "Military service".to_string(),
            "Military" => "Military service".to_string(),
            "education" => "Education".to_string(),
            "Education" => "Education".to_string(),
            "Graduation" => "Graduation".to_string(),
            "Event" => "Event".to_string(),
            _ => raw.to_string(),
        },
    }
}

pub(super) fn gender_label(_lx: &BookI18n, raw: &str) -> String {
    match raw {
        "Male" | "male" => "Male".to_string(),
        "Female" | "female" => "Female".to_string(),
        _ => raw.to_string(),
    }
}

pub(super) fn to_roman(mut n: i32) -> String {
    if n <= 0 {
        return n.to_string();
    }

    let values = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];

    let mut out = String::new();
    for (value, symbol) in values {
        while n >= value {
            out.push_str(symbol);
            n -= value;
        }
    }
    out
}
