//! Pre-seeded place data for the global places registry — Fase 24.
//!
//! Covers: Venezuela (all states + major cities), Spain (autonomous communities +
//! major cities), and the most common world countries for genealogy research.

use anyhow::{Context, Result};
use rusqlite::{Connection, params};

/// Insert all seed places. Called only when the `places` table is empty.
pub fn seed(conn: &Connection) -> Result<()> {
    // ── Countries ─────────────────────────────────────────────────────────────
    let ve = insert(conn, "country-ve", "Venezuela", "República Bolivariana de Venezuela,VE,Venezuela", "country", None, Some("VE"), None, None)?;
    let es = insert(conn, "country-es", "España", "Spain,España,ES", "country", None, Some("ES"), None, None)?;
    let us = insert(conn, "country-us", "Estados Unidos", "United States,USA,EE.UU.,US", "country", None, Some("US"), None, None)?;
    let mx = insert(conn, "country-mx", "México", "Mexico,MX", "country", None, Some("MX"), None, None)?;
    let co = insert(conn, "country-co", "Colombia", "CO", "country", None, Some("CO"), None, None)?;
    let ar = insert(conn, "country-ar", "Argentina", "AR", "country", None, Some("AR"), None, None)?;
    let br = insert(conn, "country-br", "Brasil", "Brazil,BR", "country", None, Some("BR"), None, None)?;
    let cl = insert(conn, "country-cl", "Chile", "CL", "country", None, Some("CL"), None, None)?;
    let pe = insert(conn, "country-pe", "Perú", "Peru,PE", "country", None, Some("PE"), None, None)?;
    let cu = insert(conn, "country-cu", "Cuba", "CU", "country", None, Some("CU"), None, None)?;
    let do_ = insert(conn, "country-do", "República Dominicana", "Dominican Republic,DO", "country", None, Some("DO"), None, None)?;
    let pr = insert(conn, "country-pr", "Puerto Rico", "PR", "country", None, Some("PR"), None, None)?;
    let pt = insert(conn, "country-pt", "Portugal", "PT", "country", None, Some("PT"), None, None)?;
    let fr = insert(conn, "country-fr", "Francia", "France,FR", "country", None, Some("FR"), None, None)?;
    let de = insert(conn, "country-de", "Alemania", "Germany,Deutschland,DE", "country", None, Some("DE"), None, None)?;
    let it = insert(conn, "country-it", "Italia", "Italy,IT", "country", None, Some("IT"), None, None)?;
    let gb = insert(conn, "country-gb", "Reino Unido", "United Kingdom,UK,GB", "country", None, Some("GB"), None, None)?;
    let ca = insert(conn, "country-ca", "Canadá", "Canada,CA", "country", None, Some("CA"), None, None)?;
    let au = insert(conn, "country-au", "Australia", "AU", "country", None, Some("AU"), None, None)?;
    let pa = insert(conn, "country-pa", "Panamá", "Panama,PA", "country", None, Some("PA"), None, None)?;
    let ec = insert(conn, "country-ec", "Ecuador", "EC", "country", None, Some("EC"), None, None)?;
    let bo = insert(conn, "country-bo", "Bolivia", "BO", "country", None, Some("BO"), None, None)?;
    let uy = insert(conn, "country-uy", "Uruguay", "UY", "country", None, Some("UY"), None, None)?;
    let py = insert(conn, "country-py", "Paraguay", "PY", "country", None, Some("PY"), None, None)?;
    let gt = insert(conn, "country-gt", "Guatemala", "GT", "country", None, Some("GT"), None, None)?;
    let hn = insert(conn, "country-hn", "Honduras", "HN", "country", None, Some("HN"), None, None)?;
    let sv = insert(conn, "country-sv", "El Salvador", "SV", "country", None, Some("SV"), None, None)?;
    let ni = insert(conn, "country-ni", "Nicaragua", "NI", "country", None, Some("NI"), None, None)?;
    let cr = insert(conn, "country-cr", "Costa Rica", "CR", "country", None, Some("CR"), None, None)?;
    let nl = insert(conn, "country-nl", "Países Bajos", "Netherlands,Holland,NL", "country", None, Some("NL"), None, None)?;

    // ── Venezuela — states ────────────────────────────────────────────────────
    let ve_am = insert(conn, "state-ve-amazonas", "Amazonas", "Estado Amazonas", "state", Some(ve), Some("VE"), None, None)?;
    let ve_an = insert(conn, "state-ve-anzoategui", "Anzoátegui", "Estado Anzoátegui", "state", Some(ve), Some("VE"), None, None)?;
    let ve_ap = insert(conn, "state-ve-apure", "Apure", "Estado Apure", "state", Some(ve), Some("VE"), None, None)?;
    let ve_ar = insert(conn, "state-ve-aragua", "Aragua", "Estado Aragua", "state", Some(ve), Some("VE"), None, None)?;
    let ve_ba = insert(conn, "state-ve-barinas", "Barinas", "Estado Barinas", "state", Some(ve), Some("VE"), None, None)?;
    let ve_bo = insert(conn, "state-ve-bolivar", "Bolívar", "Estado Bolívar", "state", Some(ve), Some("VE"), None, None)?;
    let ve_ca = insert(conn, "state-ve-carabobo", "Carabobo", "Estado Carabobo", "state", Some(ve), Some("VE"), None, None)?;
    let ve_co = insert(conn, "state-ve-cojedes", "Cojedes", "Estado Cojedes", "state", Some(ve), Some("VE"), None, None)?;
    let ve_da = insert(conn, "state-ve-delta-amacuro", "Delta Amacuro", "Estado Delta Amacuro", "state", Some(ve), Some("VE"), None, None)?;
    let ve_dc = insert(conn, "state-ve-distrito-capital", "Distrito Capital", "DC,Caracas", "state", Some(ve), Some("VE"), None, None)?;
    let ve_fa = insert(conn, "state-ve-falcon", "Falcón", "Estado Falcón", "state", Some(ve), Some("VE"), None, None)?;
    let ve_gu = insert(conn, "state-ve-guarico", "Guárico", "Estado Guárico", "state", Some(ve), Some("VE"), None, None)?;
    let ve_la = insert(conn, "state-ve-lara", "Lara", "Estado Lara", "state", Some(ve), Some("VE"), None, None)?;
    let ve_me = insert(conn, "state-ve-merida", "Mérida", "Estado Mérida", "state", Some(ve), Some("VE"), None, None)?;
    let ve_mi = insert(conn, "state-ve-miranda", "Miranda", "Estado Miranda", "state", Some(ve), Some("VE"), None, None)?;
    let ve_mo = insert(conn, "state-ve-monagas", "Monagas", "Estado Monagas", "state", Some(ve), Some("VE"), None, None)?;
    let ve_ne = insert(conn, "state-ve-nueva-esparta", "Nueva Esparta", "Estado Nueva Esparta,Margarita", "state", Some(ve), Some("VE"), None, None)?;
    let ve_po = insert(conn, "state-ve-portuguesa", "Portuguesa", "Estado Portuguesa", "state", Some(ve), Some("VE"), None, None)?;
    let ve_su = insert(conn, "state-ve-sucre", "Sucre", "Estado Sucre", "state", Some(ve), Some("VE"), None, None)?;
    let ve_ta = insert(conn, "state-ve-tachira", "Táchira", "Estado Táchira", "state", Some(ve), Some("VE"), None, None)?;
    let ve_tr = insert(conn, "state-ve-trujillo", "Trujillo", "Estado Trujillo", "state", Some(ve), Some("VE"), None, None)?;
    let ve_va = insert(conn, "state-ve-vargas", "La Guaira", "Estado Vargas,Vargas", "state", Some(ve), Some("VE"), None, None)?;
    let ve_ya = insert(conn, "state-ve-yaracuy", "Yaracuy", "Estado Yaracuy", "state", Some(ve), Some("VE"), None, None)?;
    let ve_zu = insert(conn, "state-ve-zulia", "Zulia", "Estado Zulia", "state", Some(ve), Some("VE"), None, None)?;

    // ── Venezuela — major cities ──────────────────────────────────────────────
    insert(conn, "city-ve-caracas", "Caracas", "Capital,Santiago de León de Caracas", "city", Some(ve_dc), Some("VE"), None, None)?;
    insert(conn, "city-ve-maracaibo", "Maracaibo", "La Chinita", "city", Some(ve_zu), Some("VE"), None, None)?;
    insert(conn, "city-ve-valencia", "Valencia", "Valencia de Venezuela", "city", Some(ve_ca), Some("VE"), None, None)?;
    insert(conn, "city-ve-barquisimeto", "Barquisimeto", "Ciudad Musical", "city", Some(ve_la), Some("VE"), None, None)?;
    insert(conn, "city-ve-maracay", "Maracay", "Ciudad Jardín", "city", Some(ve_ar), Some("VE"), None, None)?;
    insert(conn, "city-ve-barcelona", "Barcelona", "Barcelona de Venezuela", "city", Some(ve_an), Some("VE"), None, None)?;
    insert(conn, "city-ve-maturin", "Maturín", "", "city", Some(ve_mo), Some("VE"), None, None)?;
    insert(conn, "city-ve-san-cristobal", "San Cristóbal", "", "city", Some(ve_ta), Some("VE"), None, None)?;
    insert(conn, "city-ve-barinas-city", "Barinas", "Ciudad Barinas", "city", Some(ve_ba), Some("VE"), None, None)?;
    insert(conn, "city-ve-merida-city", "Mérida", "Mérida de Venezuela", "city", Some(ve_me), Some("VE"), None, None)?;
    insert(conn, "city-ve-ciudad-bolivar", "Ciudad Bolívar", "Angostura del Orinoco", "city", Some(ve_bo), Some("VE"), None, None)?;
    insert(conn, "city-ve-cumana", "Cumaná", "", "city", Some(ve_su), Some("VE"), None, None)?;
    insert(conn, "city-ve-punto-fijo", "Punto Fijo", "Carirubana", "city", Some(ve_fa), Some("VE"), None, None)?;
    insert(conn, "city-ve-los-teques", "Los Teques", "", "city", Some(ve_mi), Some("VE"), None, None)?;
    insert(conn, "city-ve-la-guaira", "La Guaira", "Maiquetía", "city", Some(ve_va), Some("VE"), None, None)?;
    insert(conn, "city-ve-puerto-ordaz", "Puerto Ordaz", "Ciudad Guayana,San Félix", "city", Some(ve_bo), Some("VE"), None, None)?;
    insert(conn, "city-ve-san-fernando", "San Fernando de Apure", "San Fernando", "city", Some(ve_ap), Some("VE"), None, None)?;
    insert(conn, "city-ve-porlamar", "Porlamar", "", "city", Some(ve_ne), Some("VE"), None, None)?;
    insert(conn, "city-ve-acarigua", "Acarigua", "", "city", Some(ve_po), Some("VE"), None, None)?;
    insert(conn, "city-ve-guanare", "Guanare", "", "city", Some(ve_po), Some("VE"), None, None)?;
    insert(conn, "city-ve-coro", "Coro", "Santa Ana de Coro", "city", Some(ve_fa), Some("VE"), None, None)?;
    insert(conn, "city-ve-tucupita", "Tucupita", "", "city", Some(ve_da), Some("VE"), None, None)?;
    insert(conn, "city-ve-san-carlos", "San Carlos", "San Carlos de Cojedes", "city", Some(ve_co), Some("VE"), None, None)?;
    insert(conn, "city-ve-calabozo", "Calabozo", "", "city", Some(ve_gu), Some("VE"), None, None)?;
    insert(conn, "city-ve-valle-de-la-pascua", "Valle de la Pascua", "", "city", Some(ve_gu), Some("VE"), None, None)?;
    insert(conn, "city-ve-trujillo-city", "Trujillo", "Trujillo de Venezuela", "city", Some(ve_tr), Some("VE"), None, None)?;
    insert(conn, "city-ve-valera", "Valera", "", "city", Some(ve_tr), Some("VE"), None, None)?;
    insert(conn, "city-ve-yaracuy-nirgua", "Nirgua", "", "city", Some(ve_ya), Some("VE"), None, None)?;
    insert(conn, "city-ve-san-felipe", "San Felipe", "San Felipe de Yaracuy", "city", Some(ve_ya), Some("VE"), None, None)?;
    insert(conn, "city-ve-pto-ayacucho", "Puerto Ayacucho", "", "city", Some(ve_am), Some("VE"), None, None)?;

    // ── Spain — autonomous communities ───────────────────────────────────────
    let es_and = insert(conn, "region-es-andalucia", "Andalucía", "Andalusia", "province", Some(es), Some("ES"), None, None)?;
    let es_ara = insert(conn, "region-es-aragon", "Aragón", "Aragon", "province", Some(es), Some("ES"), None, None)?;
    let es_ast = insert(conn, "region-es-asturias", "Asturias", "Principado de Asturias", "province", Some(es), Some("ES"), None, None)?;
    let es_bal = insert(conn, "region-es-baleares", "Islas Baleares", "Baleares,Illes Balears", "province", Some(es), Some("ES"), None, None)?;
    let es_can = insert(conn, "region-es-canarias", "Canarias", "Islas Canarias,Canary Islands", "province", Some(es), Some("ES"), None, None)?;
    let es_cnt = insert(conn, "region-es-cantabria", "Cantabria", "", "province", Some(es), Some("ES"), None, None)?;
    let es_clm = insert(conn, "region-es-castilla-la-mancha", "Castilla-La Mancha", "CLM", "province", Some(es), Some("ES"), None, None)?;
    let es_cyl = insert(conn, "region-es-castilla-leon", "Castilla y León", "CyL", "province", Some(es), Some("ES"), None, None)?;
    let es_cat = insert(conn, "region-es-cataluna", "Cataluña", "Catalonia,Catalunya", "province", Some(es), Some("ES"), None, None)?;
    let es_ext = insert(conn, "region-es-extremadura", "Extremadura", "", "province", Some(es), Some("ES"), None, None)?;
    let es_gal = insert(conn, "region-es-galicia", "Galicia", "", "province", Some(es), Some("ES"), None, None)?;
    let es_rio = insert(conn, "region-es-la-rioja", "La Rioja", "", "province", Some(es), Some("ES"), None, None)?;
    let es_mad = insert(conn, "region-es-madrid", "Madrid", "Comunidad de Madrid", "province", Some(es), Some("ES"), None, None)?;
    let es_mur = insert(conn, "region-es-murcia", "Murcia", "Región de Murcia", "province", Some(es), Some("ES"), None, None)?;
    let es_nav = insert(conn, "region-es-navarra", "Navarra", "Nafarroa", "province", Some(es), Some("ES"), None, None)?;
    let es_pv = insert(conn, "region-es-pais-vasco", "País Vasco", "Euskadi,Euskal Herria,Basque Country", "province", Some(es), Some("ES"), None, None)?;
    let es_val = insert(conn, "region-es-valencia", "Comunitat Valenciana", "Comunidad Valenciana,Valencia", "province", Some(es), Some("ES"), None, None)?;

    // ── Spain — major cities ──────────────────────────────────────────────────
    insert(conn, "city-es-madrid", "Madrid", "Villa y Corte", "city", Some(es_mad), Some("ES"), None, None)?;
    insert(conn, "city-es-barcelona", "Barcelona", "Barna", "city", Some(es_cat), Some("ES"), None, None)?;
    insert(conn, "city-es-valencia", "Valencia", "València", "city", Some(es_val), Some("ES"), None, None)?;
    insert(conn, "city-es-sevilla", "Sevilla", "Seville", "city", Some(es_and), Some("ES"), None, None)?;
    insert(conn, "city-es-zaragoza", "Zaragoza", "Saragossa", "city", Some(es_ara), Some("ES"), None, None)?;
    insert(conn, "city-es-malaga", "Málaga", "", "city", Some(es_and), Some("ES"), None, None)?;
    insert(conn, "city-es-murcia-city", "Murcia", "", "city", Some(es_mur), Some("ES"), None, None)?;
    insert(conn, "city-es-palma", "Palma", "Palma de Mallorca", "city", Some(es_bal), Some("ES"), None, None)?;
    insert(conn, "city-es-las-palmas", "Las Palmas de Gran Canaria", "Las Palmas", "city", Some(es_can), Some("ES"), None, None)?;
    insert(conn, "city-es-bilbao", "Bilbao", "Bilbo", "city", Some(es_pv), Some("ES"), None, None)?;
    insert(conn, "city-es-alicante", "Alicante", "Alacant", "city", Some(es_val), Some("ES"), None, None)?;
    insert(conn, "city-es-cordoba", "Córdoba", "", "city", Some(es_and), Some("ES"), None, None)?;
    insert(conn, "city-es-valladolid", "Valladolid", "", "city", Some(es_cyl), Some("ES"), None, None)?;
    insert(conn, "city-es-vigo", "Vigo", "", "city", Some(es_gal), Some("ES"), None, None)?;
    insert(conn, "city-es-a-coruna", "A Coruña", "La Coruña,Coruña", "city", Some(es_gal), Some("ES"), None, None)?;
    insert(conn, "city-es-granada", "Granada", "", "city", Some(es_and), Some("ES"), None, None)?;
    insert(conn, "city-es-vitoria", "Vitoria-Gasteiz", "Vitoria,Gasteiz", "city", Some(es_pv), Some("ES"), None, None)?;
    insert(conn, "city-es-oviedo", "Oviedo", "", "city", Some(es_ast), Some("ES"), None, None)?;
    insert(conn, "city-es-santa-cruz-tenerife", "Santa Cruz de Tenerife", "Tenerife", "city", Some(es_can), Some("ES"), None, None)?;
    insert(conn, "city-es-pamplona", "Pamplona", "Iruña", "city", Some(es_nav), Some("ES"), None, None)?;
    insert(conn, "city-es-logrono", "Logroño", "", "city", Some(es_rio), Some("ES"), None, None)?;
    insert(conn, "city-es-santander", "Santander", "", "city", Some(es_cnt), Some("ES"), None, None)?;
    insert(conn, "city-es-badajoz", "Badajoz", "", "city", Some(es_ext), Some("ES"), None, None)?;
    insert(conn, "city-es-toledo", "Toledo", "", "city", Some(es_clm), Some("ES"), None, None)?;
    insert(conn, "city-es-salamanca", "Salamanca", "", "city", Some(es_cyl), Some("ES"), None, None)?;

    // ── Capital cities of key countries ───────────────────────────────────────
    insert(conn, "city-us-new-york", "Nueva York", "New York,NYC,NY", "city", Some(us), Some("US"), None, None)?;
    insert(conn, "city-us-miami", "Miami", "", "city", Some(us), Some("US"), None, None)?;
    insert(conn, "city-us-los-angeles", "Los Ángeles", "Los Angeles,LA", "city", Some(us), Some("US"), None, None)?;
    insert(conn, "city-us-washington", "Washington D.C.", "Washington,DC", "city", Some(us), Some("US"), None, None)?;
    insert(conn, "city-mx-ciudad-mexico", "Ciudad de México", "CDMX,México DF,Distrito Federal", "city", Some(mx), Some("MX"), None, None)?;
    insert(conn, "city-co-bogota", "Bogotá", "Bogota", "city", Some(co), Some("CO"), None, None)?;
    insert(conn, "city-ar-buenos-aires", "Buenos Aires", "CABA", "city", Some(ar), Some("AR"), None, None)?;
    insert(conn, "city-br-sao-paulo", "São Paulo", "Sao Paulo", "city", Some(br), Some("BR"), None, None)?;
    insert(conn, "city-br-rio", "Río de Janeiro", "Rio de Janeiro,Rio", "city", Some(br), Some("BR"), None, None)?;
    insert(conn, "city-cl-santiago", "Santiago", "Santiago de Chile", "city", Some(cl), Some("CL"), None, None)?;
    insert(conn, "city-pe-lima", "Lima", "", "city", Some(pe), Some("PE"), None, None)?;
    insert(conn, "city-cu-habana", "La Habana", "Havana,Habana", "city", Some(cu), Some("CU"), None, None)?;
    insert(conn, "city-do-santo-domingo", "Santo Domingo", "", "city", Some(do_), Some("DO"), None, None)?;
    insert(conn, "city-pr-san-juan", "San Juan", "San Juan de Puerto Rico", "city", Some(pr), Some("PR"), None, None)?;
    insert(conn, "city-pt-lisboa", "Lisboa", "Lisbon", "city", Some(pt), Some("PT"), None, None)?;
    insert(conn, "city-fr-paris", "París", "Paris", "city", Some(fr), Some("FR"), None, None)?;
    insert(conn, "city-de-berlin", "Berlín", "Berlin", "city", Some(de), Some("DE"), None, None)?;
    insert(conn, "city-it-roma", "Roma", "Rome", "city", Some(it), Some("IT"), None, None)?;
    insert(conn, "city-gb-london", "Londres", "London", "city", Some(gb), Some("GB"), None, None)?;
    insert(conn, "city-ca-toronto", "Toronto", "", "city", Some(ca), Some("CA"), None, None)?;
    insert(conn, "city-pa-panama", "Ciudad de Panamá", "Panama City", "city", Some(pa), Some("PA"), None, None)?;
    insert(conn, "city-ec-quito", "Quito", "", "city", Some(ec), Some("EC"), None, None)?;
    insert(conn, "city-bo-lapaz", "La Paz", "", "city", Some(bo), Some("BO"), None, None)?;
    insert(conn, "city-uy-montevideo", "Montevideo", "", "city", Some(uy), Some("UY"), None, None)?;
    insert(conn, "city-py-asuncion", "Asunción", "Asuncion", "city", Some(py), Some("PY"), None, None)?;
    insert(conn, "city-gt-guatemala", "Ciudad de Guatemala", "Guatemala City", "city", Some(gt), Some("GT"), None, None)?;
    insert(conn, "city-hn-tegucigalpa", "Tegucigalpa", "", "city", Some(hn), Some("HN"), None, None)?;
    insert(conn, "city-sv-san-salvador", "San Salvador", "", "city", Some(sv), Some("SV"), None, None)?;
    insert(conn, "city-ni-managua", "Managua", "", "city", Some(ni), Some("NI"), None, None)?;
    insert(conn, "city-cr-san-jose", "San José", "San Jose de Costa Rica", "city", Some(cr), Some("CR"), None, None)?;
    insert(conn, "city-nl-amsterdam", "Ámsterdam", "Amsterdam", "city", Some(nl), Some("NL"), None, None)?;
    insert(conn, "city-au-sydney", "Sídney", "Sydney", "city", Some(au), Some("AU"), None, None)?;

    Ok(())
}

fn insert(
    conn: &Connection,
    slug: &str,
    name: &str,
    alt_names: &str,
    place_type: &str,
    parent_id: Option<i64>,
    country_code: Option<&str>,
    valid_from: Option<i32>,
    valid_to: Option<i32>,
) -> Result<i64> {
    conn.execute(
        "INSERT OR IGNORE INTO places(slug, name, alt_names, place_type, parent_id, country_code, valid_from, valid_to)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![slug, name, alt_names, place_type, parent_id, country_code, valid_from, valid_to],
    )
    .with_context(|| format!("insert place {slug}"))?;
    let id: i64 = conn
        .query_row("SELECT id FROM places WHERE slug = ?1", [slug], |r| r.get(0))
        .with_context(|| format!("get id for place {slug}"))?;
    Ok(id)
}
