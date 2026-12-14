#![allow(dead_code)]
//! A deterministic fake x86 machine for the two demo IDEs' CPU, Disassembly, Registers and
//! Memory windows.
//!
//! This is sample data, not an interpreter. Every debug-script step has a fixed register
//! snapshot, a short instruction listing and the same memory and stack images, so the
//! windows, their changed-value marks and their tests are reproducible. The listing and
//! addresses are modelled on a 2002-era 32-bit debugger; the byte values and the exact
//! register contents are original sample data.
//!
//! Both examples include this file (`#[path = "../../shared/cpu.rs"] mod cpu;`). It has no UI
//! code and no dependencies beyond `std`.

/// The number of debug-script steps the model covers.
pub const STEP_COUNT: usize = 15;

/// The first byte of the demo memory image.
pub const MEMORY_BASE: u32 = 0x0012_F5A0;

/// The first dword of the demo machine stack.
pub const STACK_BASE: u32 = 0x0012_FF60;

/// The demo program's only thread, shown in Studio's CPU window caption.
pub const THREAD_ID: u32 = 0x0F2C;

/// The x86 registers the windows show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registers {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
    pub esi: u32,
    pub edi: u32,
    pub ebp: u32,
    pub esp: u32,
    pub eip: u32,
    /// The EFLAGS dword; the individual flags are decoded by [`Flag`].
    pub efl: u32,
}

/// The register names in the order both examples show them.
pub const REGISTER_NAMES: [&str; 10] = [
    "EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "EBP", "ESP", "EIP", "EFL",
];

impl Registers {
    /// The value of a register by its upper-case name, or `None`.
    pub fn get(&self, name: &str) -> Option<u32> {
        Some(match name {
            "EAX" => self.eax,
            "EBX" => self.ebx,
            "ECX" => self.ecx,
            "EDX" => self.edx,
            "ESI" => self.esi,
            "EDI" => self.edi,
            "EBP" => self.ebp,
            "ESP" => self.esp,
            "EIP" => self.eip,
            "EFL" => self.efl,
            _ => return None,
        })
    }

    /// Sets a register by its upper-case name. Returns whether the name was known.
    pub fn set(&mut self, name: &str, value: u32) -> bool {
        let slot = match name {
            "EAX" => &mut self.eax,
            "EBX" => &mut self.ebx,
            "ECX" => &mut self.ecx,
            "EDX" => &mut self.edx,
            "ESI" => &mut self.esi,
            "EDI" => &mut self.edi,
            "EBP" => &mut self.ebp,
            "ESP" => &mut self.esp,
            "EIP" => &mut self.eip,
            "EFL" => &mut self.efl,
            _ => return false,
        };
        *slot = value;
        true
    }

    /// The flags decoded from `efl`.
    pub fn flag(&self, flag: Flag) -> bool {
        self.efl & flag.bit() != 0
    }

    /// The register values, in [`REGISTER_NAMES`] order.
    pub fn values(&self) -> [(&'static str, u32); 10] {
        [
            ("EAX", self.eax),
            ("EBX", self.ebx),
            ("ECX", self.ecx),
            ("EDX", self.edx),
            ("ESI", self.esi),
            ("EDI", self.edi),
            ("EBP", self.ebp),
            ("ESP", self.esp),
            ("EIP", self.eip),
            ("EFL", self.efl),
        ]
    }
}

/// The window's short flag letters, in display order.
pub const FLAGS: [Flag; 9] = [
    Flag::Carry,
    Flag::Parity,
    Flag::Auxiliary,
    Flag::Zero,
    Flag::Sign,
    Flag::Trap,
    Flag::Interrupt,
    Flag::Direction,
    Flag::Overflow,
];

/// One x86 status flag, named as the CPU window writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// CF, EFLAGS bit 0.
    Carry,
    /// PF, bit 2.
    Parity,
    /// AF, bit 4.
    Auxiliary,
    /// ZF, bit 6.
    Zero,
    /// SF, bit 7.
    Sign,
    /// TF, bit 8.
    Trap,
    /// IF, bit 9.
    Interrupt,
    /// DF, bit 10.
    Direction,
    /// OF, bit 11.
    Overflow,
}

impl Flag {
    /// The single-letter name the CPU window shows.
    pub fn letter(self) -> char {
        match self {
            Flag::Carry => 'c',
            Flag::Parity => 'p',
            Flag::Auxiliary => 'a',
            Flag::Zero => 'z',
            Flag::Sign => 's',
            Flag::Trap => 't',
            Flag::Interrupt => 'i',
            Flag::Direction => 'd',
            Flag::Overflow => 'o',
        }
    }

    /// The EFLAGS bit this flag lives in.
    pub fn bit(self) -> u32 {
        1 << match self {
            Flag::Carry => 0,
            Flag::Parity => 2,
            Flag::Auxiliary => 4,
            Flag::Zero => 6,
            Flag::Sign => 7,
            Flag::Trap => 8,
            Flag::Interrupt => 9,
            Flag::Direction => 10,
            Flag::Overflow => 11,
        }
    }

    /// The long name, for accessibility and tooltips.
    pub fn name(self) -> &'static str {
        match self {
            Flag::Carry => "Carry",
            Flag::Parity => "Parity",
            Flag::Auxiliary => "Auxiliary carry",
            Flag::Zero => "Zero",
            Flag::Sign => "Sign",
            Flag::Trap => "Trap",
            Flag::Interrupt => "Interrupt enable",
            Flag::Direction => "Direction",
            Flag::Overflow => "Overflow",
        }
    }
}

/// One disassembly row: an address, the instruction bytes and the mnemonic text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    pub address: u32,
    pub bytes: &'static str,
    pub text: &'static str,
}

/// A short listing per debug-script step. The first row is the stopped instruction (EIP);
/// the following rows are the rest of that source statement's code.
pub const LISTINGS: [&[Instruction]; STEP_COUNT] = [
    &[
        Instruction {
            address: 0x0040_1A3C,
            bytes: "55",
            text: "push ebp",
        },
        Instruction {
            address: 0x0040_1A3D,
            bytes: "8BEC",
            text: "mov ebp,esp",
        },
        Instruction {
            address: 0x0040_1A3F,
            bytes: "6A FF",
            text: "push 0FFFFFFFFh",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A41,
            bytes: "68 30 A1 40 00",
            text: "push 0040A130",
        },
        Instruction {
            address: 0x0040_1A46,
            bytes: "8D 4D FC",
            text: "lea ecx,[ebp-4]",
        },
        Instruction {
            address: 0x0040_1A49,
            bytes: "E8 D2 F6 FF FF",
            text: "call 00401120",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A4E,
            bytes: "8B 45 FC",
            text: "mov eax,[ebp-4]",
        },
        Instruction {
            address: 0x0040_1A51,
            bytes: "50",
            text: "push eax",
        },
        Instruction {
            address: 0x0040_1A52,
            bytes: "68 40 A1 40 00",
            text: "push 0040A140",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A57,
            bytes: "8B 4D FC",
            text: "mov ecx,[ebp-4]",
        },
        Instruction {
            address: 0x0040_1A5A,
            bytes: "83 C1 04",
            text: "add ecx,4",
        },
        Instruction {
            address: 0x0040_1A5D,
            bytes: "51",
            text: "push ecx",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A5E,
            bytes: "6A 10",
            text: "push 10h",
        },
        Instruction {
            address: 0x0040_1A60,
            bytes: "E8 7B F5 FF FF",
            text: "call 004010E0",
        },
        Instruction {
            address: 0x0040_1A65,
            bytes: "8B 4D FC",
            text: "mov ecx,[ebp-4]",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A68,
            bytes: "89 41 08",
            text: "mov [ecx+8],eax",
        },
        Instruction {
            address: 0x0040_1A6B,
            bytes: "8B 4D FC",
            text: "mov ecx,[ebp-4]",
        },
        Instruction {
            address: 0x0040_1A6E,
            bytes: "C7 41 0C A0 A1 40 00",
            text: "mov dword ptr [ecx+0Ch],0040A1A0",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A75,
            bytes: "55",
            text: "push ebp",
        },
        Instruction {
            address: 0x0040_1A76,
            bytes: "8BEC",
            text: "mov ebp,esp",
        },
        Instruction {
            address: 0x0040_1A78,
            bytes: "6A FF",
            text: "push 0FFFFFFFFh",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A7A,
            bytes: "8D 45 F8",
            text: "lea eax,[ebp-8]",
        },
        Instruction {
            address: 0x0040_1A7D,
            bytes: "50",
            text: "push eax",
        },
        Instruction {
            address: 0x0040_1A7E,
            bytes: "8B 4D FC",
            text: "mov ecx,[ebp-4]",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A81,
            bytes: "E8 9A F6 FF FF",
            text: "call 00401120",
        },
        Instruction {
            address: 0x0040_1A86,
            bytes: "8B 4D F8",
            text: "mov ecx,[ebp-8]",
        },
        Instruction {
            address: 0x0040_1A89,
            bytes: "E8 42 F5 FF FF",
            text: "call 00400DD0",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A8E,
            bytes: "55",
            text: "push ebp",
        },
        Instruction {
            address: 0x0040_1A8F,
            bytes: "8BEC",
            text: "mov ebp,esp",
        },
        Instruction {
            address: 0x0040_1A91,
            bytes: "83 EC 08",
            text: "sub esp,8",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A94,
            bytes: "8D 4D F8",
            text: "lea ecx,[ebp-8]",
        },
        Instruction {
            address: 0x0040_1A97,
            bytes: "E8 84 F6 FF FF",
            text: "call 00401120",
        },
        Instruction {
            address: 0x0040_1A9C,
            bytes: "8D 4D F8",
            text: "lea ecx,[ebp-8]",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1A9F,
            bytes: "E8 1C F5 FF FF",
            text: "call 00400FC0",
        },
        Instruction {
            address: 0x0040_1AA4,
            bytes: "33C0",
            text: "xor eax,eax",
        },
        Instruction {
            address: 0x0040_1AA6,
            bytes: "C9",
            text: "leave",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1AA7,
            bytes: "55",
            text: "push ebp",
        },
        Instruction {
            address: 0x0040_1AA8,
            bytes: "8BEC",
            text: "mov ebp,esp",
        },
        Instruction {
            address: 0x0040_1AAA,
            bytes: "8B 4D FC",
            text: "mov ecx,[ebp-4]",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1AAD,
            bytes: "8B 41 08",
            text: "mov eax,[ecx+8]",
        },
        Instruction {
            address: 0x0040_1AB0,
            bytes: "85C0",
            text: "test eax,eax",
        },
        Instruction {
            address: 0x0040_1AB2,
            bytes: "74 05",
            text: "je 00401AB9",
        },
    ],
    &[
        Instruction {
            address: 0x0040_1AB4,
            bytes: "55",
            text: "push ebp",
        },
        Instruction {
            address: 0x0040_1AB5,
            bytes: "8BEC",
            text: "mov ebp,esp",
        },
        Instruction {
            address: 0x0040_1AB7,
            bytes: "6A 01",
            text: "push 1",
        },
    ],
];

/// The register snapshots, one per debug-script step. `eip` is filled in from [`LISTINGS`].
const REGISTER_STATES: [Registers; STEP_COUNT] = [
    Registers {
        eax: 0x0012_F5A0,
        ebx: 0x7FFD_F000,
        ecx: 0x0040_A130,
        edx: 0x0012_FF68,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF80,
        esp: 0x0012_FF6C,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0012_F5A0,
        ebx: 0x7FFD_F000,
        ecx: 0x0012_FF50,
        edx: 0x0012_FF68,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF80,
        esp: 0x0012_FF68,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0000_0000,
        ebx: 0x7FFD_F000,
        ecx: 0x0012_FF50,
        edx: 0x0012_FF68,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF80,
        esp: 0x0012_FF64,
        eip: 0,
        efl: 0x0000_0202,
    },
    Registers {
        eax: 0x0000_0000,
        ebx: 0x7FFD_F000,
        ecx: 0x0012_FF50,
        edx: 0x0012_FF68,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF80,
        esp: 0x0012_FF60,
        eip: 0,
        efl: 0x0000_0202,
    },
    Registers {
        eax: 0x00A4_1B30,
        ebx: 0x7FFD_F000,
        ecx: 0x0012_FF50,
        edx: 0x0040_A130,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF80,
        esp: 0x0012_FF5C,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x00A4_1B30,
        ebx: 0x7FFD_F000,
        ecx: 0x0040_A130,
        edx: 0x0040_A1A0,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF80,
        esp: 0x0012_FF58,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0012_F5A0,
        ebx: 0x7FFD_F000,
        ecx: 0x0040_A130,
        edx: 0x0040_A1A0,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FEF0,
        esp: 0x0012_FEDC,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0012_FEE8,
        ebx: 0x7FFD_F000,
        ecx: 0x0040_A130,
        edx: 0x0040_A1A0,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FEF0,
        esp: 0x0012_FED8,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0000_0000,
        ebx: 0x7FFD_F000,
        ecx: 0x00A4_1C80,
        edx: 0x0040_A1A0,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FEF0,
        esp: 0x0012_FED4,
        eip: 0,
        efl: 0x0000_0202,
    },
    Registers {
        eax: 0x00A4_1B30,
        ebx: 0x7FFD_F000,
        ecx: 0x0040_A130,
        edx: 0x0040_A1A0,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF20,
        esp: 0x0012_FF0C,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0012_FF18,
        ebx: 0x7FFD_F000,
        ecx: 0x0040_A130,
        edx: 0x0012_FF20,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF20,
        esp: 0x0012_FF08,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0000_0000,
        ebx: 0x7FFD_F000,
        ecx: 0x0012_FF20,
        edx: 0x0012_FF20,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF20,
        esp: 0x0012_FF20,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x0000_0000,
        ebx: 0x7FFD_F000,
        ecx: 0x0012_FF10,
        edx: 0x0012_FF20,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF10,
        esp: 0x0012_FEFC,
        eip: 0,
        efl: 0x0000_0246,
    },
    Registers {
        eax: 0x00A4_1C80,
        ebx: 0x7FFD_F000,
        ecx: 0x00A4_1C80,
        edx: 0x0012_FF20,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF10,
        esp: 0x0012_FEF8,
        eip: 0,
        efl: 0x0000_0202,
    },
    Registers {
        eax: 0x00A4_1D10,
        ebx: 0x0000_0001,
        ecx: 0x00A4_1D10,
        edx: 0x0012_FF20,
        esi: 0x0040_A0A8,
        edi: 0x0012_FF50,
        ebp: 0x0012_FF30,
        esp: 0x0012_FF2C,
        eip: 0,
        efl: 0x0000_0246,
    },
];

/// The register snapshot for a script step (clamped to the script).
pub fn registers(step: usize) -> Registers {
    let step = step.min(STEP_COUNT - 1);
    let mut registers = REGISTER_STATES[step];
    registers.eip = LISTINGS[step][0].address;
    registers
}

/// The names of the registers whose values differ between two snapshots.
pub fn changed_registers(previous: &Registers, current: &Registers) -> Vec<&'static str> {
    let mut changed = Vec::new();
    for (name, value) in current.values() {
        if previous.get(name) != Some(value) {
            changed.push(name);
        }
    }
    changed
}

/// The flags whose values differ between two snapshots.
pub fn changed_flags(previous: &Registers, current: &Registers) -> Vec<Flag> {
    FLAGS
        .into_iter()
        .filter(|flag| previous.flag(*flag) != current.flag(*flag))
        .collect()
}

/// The instruction listing for a script step (clamped to the script).
pub fn listing(step: usize) -> &'static [Instruction] {
    LISTINGS[step.min(STEP_COUNT - 1)]
}

/// The address the step stops at.
pub fn step_address(step: usize) -> u32 {
    listing(step)[0].address
}

/// The script step and row that contain `address`, or the nearest row's step and row.
pub fn step_for_address(address: u32) -> (usize, usize) {
    let mut best = (0usize, 0usize);
    let mut best_distance = u32::MAX;
    for (step, rows) in LISTINGS.iter().enumerate() {
        for (row, instruction) in rows.iter().enumerate() {
            let distance = instruction.address.abs_diff(address);
            if distance < best_distance {
                best = (step, row);
                best_distance = distance;
            }
        }
    }
    best
}

/// The demo's memory image: a few printable strings and some dwords.
pub fn image() -> Vec<u8> {
    let mut memory = vec![0u8; 0x100];
    let put = |memory: &mut Vec<u8>, offset: usize, text: &[u8]| {
        memory[offset..offset + text.len()].copy_from_slice(text);
    };
    put(&mut memory, 0x00, b"Hello, debugger!\0");
    put(&mut memory, 0x20, &0x2Au32.to_le_bytes());
    put(&mut memory, 0x24, &0x0000_0007u32.to_le_bytes());
    put(&mut memory, 0x28, &0x0012_FF80u32.to_le_bytes());
    put(&mut memory, 0x30, b"Bevel CPU\0");
    put(&mut memory, 0x40, &0x0040_1A3Cu32.to_le_bytes());
    put(&mut memory, 0x44, &0x0000_0001u32.to_le_bytes());
    put(&mut memory, 0x50, b"Unit1.cpp\0");
    put(&mut memory, 0x60, &0xDEAD_BEEFu32.to_le_bytes());
    put(&mut memory, 0x70, b"memory\0");
    for (offset, byte) in memory.iter_mut().enumerate().skip(0x80) {
        *byte = (offset as u8) ^ 0xA5;
    }
    memory
}

/// How the memory pane groups its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpMode {
    /// One byte per unit.
    Bytes,
    /// One little-endian 16-bit word per unit.
    Words,
    /// One little-endian 32-bit dword per unit.
    DWords,
}

/// One row of a memory dump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DumpRow {
    /// The row's first address.
    pub address: u32,
    /// The grouped hexadecimal values, upper case.
    pub hex: String,
    /// The printable bytes, `.` for anything outside `0x20..=0x7E`.
    pub ascii: String,
}

impl DumpRow {
    /// The bytes this row covers, one per unit times its unit width.
    pub fn byte_count(&self) -> usize {
        self.ascii.len()
    }
}

/// Reads a little-endian value from the image at `address`, or zero outside it.
pub fn read(image: &[u8], address: u32, width: usize) -> u32 {
    let mut value = 0u32;
    for index in 0..width {
        let offset = address.wrapping_sub(MEMORY_BASE) as usize + index;
        let byte = image.get(offset).copied().unwrap_or(0) as u32;
        value |= byte << (index * 8);
    }
    value
}

/// Dumps `rows` rows of `units` units each, starting at `address`.
pub fn dump(image: &[u8], address: u32, rows: usize, units: usize, mode: DumpMode) -> Vec<DumpRow> {
    let width = match mode {
        DumpMode::Bytes => 1,
        DumpMode::Words => 2,
        DumpMode::DWords => 4,
    };
    let mut out = Vec::with_capacity(rows);
    for row in 0..rows {
        let start = address.wrapping_add((row * units * width) as u32);
        let mut hex = String::new();
        let mut ascii = String::new();
        for unit in 0..units {
            let unit_address = start.wrapping_add((unit * width) as u32);
            let value = read(image, unit_address, width);
            if unit > 0 {
                hex.push(' ');
            }
            match mode {
                DumpMode::Bytes => hex.push_str(&format!("{value:02X}")),
                DumpMode::Words => hex.push_str(&format!("{value:04X}")),
                DumpMode::DWords => hex.push_str(&format!("{value:08X}")),
            }
            for index in 0..width {
                let byte = read(image, unit_address.wrapping_add(index as u32), 1) as u8;
                ascii.push(if (0x20..=0x7E).contains(&byte) {
                    byte as char
                } else {
                    '.'
                });
            }
        }
        out.push(DumpRow {
            address: start,
            hex,
            ascii,
        });
    }
    out
}

/// The demo stack's dwords, first row at [`STACK_BASE`].
pub const STACK: [u32; 12] = [
    0x0012_FF80,
    0x0040_1AA6,
    0x0012_FF68,
    0x0012_FF50,
    0x0000_0000,
    0x0040_A130,
    0x0000_0001,
    0x0012_FF20,
    0x0040_A1A0,
    0x0000_0007,
    0x0000_002A,
    0xDEAD_BEEF,
];

/// One row of the machine stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackRow {
    pub address: u32,
    pub value: u32,
}

/// The machine stack rows, top first.
pub fn stack() -> Vec<StackRow> {
    STACK
        .iter()
        .enumerate()
        .map(|(index, value)| StackRow {
            address: STACK_BASE + (index as u32) * 4,
            value: *value,
        })
        .collect()
}

/// Parses an address typed into a Go to Address box: decimal, `0x` or `$` hex, or bare hex
/// once the text contains an A–F digit.
pub fn parse_address(text: &str) -> Option<u32> {
    let text = text.trim().replace('_', "");
    if text.is_empty() {
        return None;
    }
    let (digits, radix) = if let Some(rest) = text.strip_prefix("0x").or(text.strip_prefix("0X")) {
        (rest, 16)
    } else if let Some(rest) = text.strip_prefix('$') {
        (rest, 16)
    } else if text
        .chars()
        .any(|c| c.is_ascii_hexdigit() && !c.is_ascii_digit())
    {
        (text.as_str(), 16)
    } else {
        (text.as_str(), 10)
    };
    u32::from_str_radix(digits, radix).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_a_register_snapshot_at_its_first_instruction() {
        for step in 0..STEP_COUNT {
            let registers = registers(step);
            assert_eq!(registers.eip, listing(step)[0].address);
            assert_eq!(registers.get("EAX"), Some(registers.eax));
            assert_eq!(registers.get("nope"), None);
        }
    }

    #[test]
    fn changed_registers_and_flags_compare_two_snapshots() {
        let previous = registers(12);
        let current = registers(13);
        let changed = changed_registers(&previous, &current);
        assert!(changed.contains(&"EAX"));
        assert!(changed.contains(&"ECX"));
        assert!(!changed.contains(&"EBX"));
        let flags = changed_flags(&previous, &current);
        assert!(flags.contains(&Flag::Zero));
        assert!(Flag::Zero.bit() == 1 << 6);
    }

    #[test]
    fn addresses_parse_in_the_dialog_forms() {
        assert_eq!(parse_address("401AAD"), Some(0x0040_1AAD));
        assert_eq!(parse_address("0x12F5E0"), Some(0x0012_F5E0));
        assert_eq!(parse_address("$12F5E0"), Some(0x0012_F5E0));
        assert_eq!(parse_address("123"), Some(123));
        assert_eq!(parse_address(""), None);
    }

    #[test]
    fn the_dump_groups_bytes_and_prints_ascii() {
        let image = image();
        let rows = dump(&image, MEMORY_BASE, 1, 8, DumpMode::Bytes);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].address, MEMORY_BASE);
        assert_eq!(rows[0].hex, "48 65 6C 6C 6F 2C 20 64");
        assert_eq!(rows[0].ascii, "Hello, d");
        let words = dump(&image, MEMORY_BASE, 1, 2, DumpMode::Words);
        assert_eq!(words[0].hex, "6548 6C6C");
        let dwords = dump(&image, MEMORY_BASE, 1, 1, DumpMode::DWords);
        assert_eq!(dwords[0].hex, "6C6C6548");
    }

    #[test]
    fn an_address_finds_the_nearest_listing_row() {
        assert_eq!(step_for_address(0x0040_1AAD), (13, 0));
        assert_eq!(step_for_address(0x0040_1AAE), (13, 0));
        assert_eq!(step_for_address(0xFFFF_FFFF).0, STEP_COUNT - 1);
    }

    #[test]
    fn the_stack_starts_at_its_base_and_advances_by_four() {
        let rows = stack();
        assert_eq!(rows[1].address, STACK_BASE + 4);
        assert_eq!(rows[0].value, STACK[0]);
    }
}
