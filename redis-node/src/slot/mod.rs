use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub enum ValorSlot {
    String(String),
    List(Vec<String>),
    Set(HashSet<String>),
}

#[derive(Clone)]
pub struct Slot {
    id: u16,
    claves: HashMap<String, ValorSlot>,
}

impl Slot {
    pub fn new(id: u16) -> Self {
        Slot {
            id,
            claves: HashMap::new(),
        }
    }

    pub fn get_claves(&self) -> &HashMap<String, ValorSlot> {
        &self.claves
    }
    pub fn get_claves_mut(&mut self) -> &mut HashMap<String, ValorSlot> {
        &mut self.claves
    }

    pub fn get_claves_len(&self) -> usize {
        self.claves.len()
    }

    pub fn get_id(&self) -> u16 {
        self.id
    }

    pub fn get_clave(&self, clave: &str) -> Option<&ValorSlot> {
        self.claves.get(clave)
    }

    pub fn get_clave_mut(&mut self, clave: &str) -> Option<&mut ValorSlot> {
        self.claves.get_mut(clave)
    }

    pub fn set_clave(&mut self, clave: String, valor: ValorSlot) {
        self.claves.insert(clave, valor);
    }

    pub fn eliminar_clave(&mut self, clave: &str) {
        self.claves.remove(clave);
    }
}
