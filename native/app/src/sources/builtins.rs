//! Stable project keys, display names and source templates for each entry type.
pub struct Builtin {
    pub id: &'static str,
    pub label: &'static str,
    pub template: &'static str,
}

pub struct Catalog {
    // Projects without an explicit selection always use this original implementation.
    default: Builtin,
    others: &'static [Builtin],
}

impl Catalog {
    pub fn options(&self) -> impl Iterator<Item = &Builtin> {
        std::iter::once(&self.default).chain(self.others)
    }

    pub fn find(&self, id: Option<&str>) -> Option<&Builtin> {
        match id {
            None => Some(&self.default),
            Some(id) => self.options().find(|item| item.id == id),
        }
    }

    pub fn template(&self, id: Option<&str>) -> Result<&'static str, String> {
        self.find(id)
            .map(|item| item.template)
            .ok_or_else(|| "内置实现不可用，请重新选择。".into())
    }
}

pub static C6655_BOARD: Catalog = Catalog {
    default: Builtin {
        id: "som_tl665xf",
        label: "SOM-TL665xF",
        template: include_str!("../../../../dsp/targets/c6655/board/c6655_board.c"),
    },
    others: &[],
};

pub static ALGORITHM: Catalog = Catalog {
    default: Builtin {
        id: "zero_output",
        label: "零输出示例",
        template: include_str!("../generation/templates/dsp_algorithm.c.in"),
    },
    others: &[],
};

pub static F28377D_BOARD: Catalog = Catalog {
    default: Builtin {
        id: "f28377d_cpu1",
        label: "F28377D CPU1 · 200 MHz",
        template: include_str!("../../../../dsp/targets/f28377d/board/f28377d_board.c"),
    },
    others: &[],
};

pub fn board(kind: crate::model::TargetKind) -> &'static Catalog {
    match kind {
        crate::model::TargetKind::C6655 => &C6655_BOARD,
        crate::model::TargetKind::F28377D => &F28377D_BOARD,
    }
}
