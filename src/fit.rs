//! Qué hacer cuando el contenido no cabe en la pantalla. Solo cuentas, sin nada de Windows.

/// Un elemento del dock, en unidades sin escala.
#[derive(Clone, Default)]
pub struct Cell {
    pub width: f32,
    /// Separación con el siguiente.
    pub gap: f32,
    /// Ancho recogido y nivel a partir del cual se usa; 0 si no se recoge.
    pub compact: f32,
    pub level: u8,
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    /// Se recogen los elementos cuyo nivel no pase de este.
    pub level: u8,
    /// Factor sobre el tamaño elegido por el usuario.
    pub scale: f32,
    /// Elementos que pasan al menú «+N».
    pub hide: Vec<usize>,
}

const LEVELS: u8 = 4;
/// Primero se encoge, a saltos, hasta aquí; menos solo si ni escondiendo apps cabe.
const SCALES: [f32; 4] = [0.95, 0.9, 0.85, 0.8];
const LAST_RESORT: f32 = 0.5;

/// `evict`: elementos que se pueden esconder, por orden. `more`: hueco del botón «+N».
pub fn plan(room: f32, cells: &[Cell], evict: &[usize], more: f32) -> Plan {
    let width = |level: u8, hide: &[usize]| {
        let shown = cells.iter().enumerate().filter(|(i, _)| !hide.contains(i));
        let sum: f32 = shown.map(|(_, c)| c.gap + if c.level > 0 && c.level <= level { c.compact } else { c.width }).sum();
        sum + if hide.is_empty() { 0.0 } else { more }
    };
    for level in 0..=LEVELS {
        if width(level, &[]) <= room {
            return Plan { level, scale: 1.0, hide: vec![] };
        }
    }
    let all = width(LEVELS, &[]);
    if let Some(scale) = SCALES.into_iter().find(|k| all * k <= room) {
        return Plan { level: LEVELS, scale, hide: vec![] };
    }
    let min = SCALES[SCALES.len() - 1];
    for n in 1..=evict.len() {
        if width(LEVELS, &evict[..n]) * min <= room {
            return Plan { level: LEVELS, scale: min, hide: evict[..n].to_vec() };
        }
    }
    let scale = (room / width(LEVELS, evict)).clamp(LAST_RESORT, min);
    Plan { level: LEVELS, scale, hide: evict.to_vec() }
}

/// Orden nuevo tras arrastrar, sin perder el sitio de lo que está escondido: sigue tras su vecino anterior.
pub fn merge(before: &[String], visible: Vec<String>) -> Vec<String> {
    let mut out = visible;
    for (i, id) in before.iter().enumerate() {
        if !out.contains(id) {
            let at = before[..i].last().and_then(|p| out.iter().position(|o| o == p)).map_or(0, |p| p + 1);
            out.insert(at, id.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MORE: f32 = 53.0;

    /// Dock como el real: cuatro widgets que se recogen y `n` apps a partir del índice 4.
    fn dock(n: usize) -> (Vec<Cell>, Vec<usize>) {
        let mut v: Vec<Cell> = [(168.0, 76.0), (196.0, 39.0), (226.0, 39.0), (184.0, 42.0)]
            .iter()
            .enumerate()
            .map(|(i, (w, c))| Cell { width: *w, gap: 10.0, compact: *c, level: i as u8 + 1 })
            .collect();
        v.extend((0..n).map(|_| Cell { width: 39.0, gap: 14.0, ..Default::default() }));
        (v, (4..4 + n).collect())
    }

    fn used(p: &Plan, v: &[Cell]) -> f32 {
        let w: f32 = (0..v.len())
            .filter(|i| !p.hide.contains(i))
            .map(|i| v[i].gap + if v[i].level > 0 && v[i].level <= p.level { v[i].compact } else { v[i].width })
            .sum();
        (w + if p.hide.is_empty() { 0.0 } else { MORE }) * p.scale
    }

    #[test]
    fn si_cabe_no_cambia_nada() {
        let (v, e) = dock(5);
        assert_eq!(plan(2000.0, &v, &e, MORE), Plan { level: 0, scale: 1.0, hide: vec![] });
    }

    #[test]
    fn cada_paso_solo_si_el_anterior_no_basta() {
        let (v, e) = dock(10);
        let mut last = (0, 1.0, 0);
        for room in (300..1500).rev() {
            let p = plan(room as f32, &v, &e, MORE);
            let now = (p.level, p.scale, p.hide.len());
            assert!(now.0 >= last.0 && now.1 <= last.1 && now.2 >= last.2, "{room}: {last:?} -> {now:?}");
            assert!(p.scale == 1.0 || p.level == LEVELS);
            assert!(p.hide.is_empty() || p.scale <= 0.8);
            last = now;
        }
        assert!(last.2 > 0);
    }

    #[test]
    fn siempre_cabe() {
        for n in 0..80 {
            let (v, e) = dock(n);
            for room in (400..4000).step_by(13) {
                let p = plan(room as f32, &v, &e, MORE);
                assert!(used(&p, &v) <= room as f32 + 0.01, "{n} apps en {room}: {p:?}");
            }
        }
    }

    #[test]
    fn esconde_en_el_orden_dado() {
        let (v, _) = dock(6);
        let p = plan(400.0, &v, &[7, 5, 9, 4], MORE);
        assert!(!p.hide.is_empty() && [7, 5, 9, 4].starts_with(&p.hide));
    }

    #[test]
    fn arrastrar_no_pierde_lo_escondido() {
        let s = |t: &str| t.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(merge(&s("a b c d e"), s("e a d")), s("e a b c d"));
        assert_eq!(merge(&s("x a b"), s("b a")), s("x b a"));
        assert_eq!(merge(&s("a b"), s("b a")), s("b a"));
    }
}
