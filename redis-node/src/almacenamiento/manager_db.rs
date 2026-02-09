use crate::slot::Slot;
use crate::slot::ValorSlot;
use shared::hash_slots as hashSlot;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
//use std::fs::File;
//use std::io::{BufRead, BufReader, BufWriter, Write};
//use std::path::Path;

#[derive(Default)]
pub struct Manager {
    slots: Arc<Mutex<HashMap<u16, Slot>>>,
}

impl Manager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn obtener_numero_slot(&self, clave: &str) -> u16 {
        hashSlot::calcular_hash_slot(clave)
    }

    fn obtener_slot(&self, slot: u16) -> Option<Slot> {
        let slots_guard = self.slots.lock().ok()?;
        slots_guard.get(&slot).cloned()
    }

    fn asignar(&self, clave: String, valor: ValorSlot) {
        let slot_id = self.obtener_numero_slot(&clave);
        let mut slots_guard = self.slots.lock().unwrap();

        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            slot.set_clave(clave, valor);
        } else {
            let mut nuevo_slot = Slot::new(slot_id);
            nuevo_slot.set_clave(clave, valor);
            slots_guard.insert(slot_id, nuevo_slot);
        }
    }

    fn eliminar(&mut self, clave: &str) {
        let slot_id = self.obtener_numero_slot(clave);
        let mut slots_guard = self.slots.lock().unwrap();
        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            slot.eliminar_clave(clave);
            if slot.get_claves_len() == 0 {
                slots_guard.remove(&slot_id);
            }
        } else {
            println!("Error: La clave '{}' no existe", clave);
        }
    }

    fn incrementar(&mut self, clave: &str) {
        let slot_id = self.obtener_numero_slot(clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");

        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(valor_slot) = slot.get_clave_mut(clave) {
                if let ValorSlot::String(s) = valor_slot {
                    if let Ok(num) = s.parse::<i32>() {
                        *s = (num + 1).to_string();
                    } else {
                        println!(
                            "Error: No se puede incrementar el valor de la clave '{}', no es un número válido",
                            clave
                        );
                    }
                } else {
                    println!("Error: La clave '{}' no es un String", clave);
                }
            } else {
                println!("Error: La clave '{}' no existe en el slot", clave);
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }
    }

    fn decrementar(&mut self, clave: &str) {
        let slot_id = self.obtener_numero_slot(clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");

        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(valor_slot) = slot.get_clave_mut(clave) {
                if let ValorSlot::String(s) = valor_slot {
                    if let Ok(num) = s.parse::<i32>() {
                        *s = (num - 1).to_string();
                    } else {
                        println!(
                            "Error: No se puede incrementar el valor de la clave '{}', no es un número válido",
                            clave
                        );
                    }
                } else {
                    println!("Error: La clave '{}' no es un String", clave);
                }
            } else {
                println!("Error: La clave '{}' no existe en el slot", clave);
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }
    }

    fn anidar(&mut self, clave: &str, valor: &str) {
        let slot_id = self.obtener_numero_slot(clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");

        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(valor_slot) = slot.get_clave_mut(clave) {
                if let ValorSlot::String(s) = valor_slot {
                    s.push(' ');
                    s.push_str(valor);
                } else {
                    println!("Error: La clave '{}' no es un String", clave);
                }
            } else {
                println!("Error: La clave '{}' no existe en el slot", clave);
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }
    }

    //// STRING COMANDOS //

    pub fn asignar_string(&mut self, clave: String, valor: String) {
        self.asignar(clave, ValorSlot::String(valor));
    }

    pub fn obtener_string(&self, clave: String) -> Option<String> {
        let slot_id = self.obtener_numero_slot(&clave);
        self.obtener_slot(slot_id).and_then(|slot_map| {
            if let Some(ValorSlot::String(s)) = slot_map.get_clave(&clave) {
                Some(s.clone())
            } else {
                None
            }
        })
    }

    pub fn eliminar_string(&mut self, clave: String) {
        self.eliminar(&clave);
    }

    pub fn existe_string(&self, clave: String) -> bool {
        let slot_id = self.obtener_numero_slot(&clave);
        self.obtener_slot(slot_id)
            .and_then(|slot_map| match slot_map.get_clave(&clave) {
                Some(ValorSlot::String(_)) => Some(true),
                _ => None,
            })
            .unwrap_or(false)
    }

    pub fn incrementar_string(&mut self, clave: String) {
        self.incrementar(&clave);
    }

    pub fn decrementar_string(&mut self, clave: String) {
        self.decrementar(&clave);
    }

    pub fn anidar_string(&mut self, clave: String, valor: String) {
        self.anidar(&clave, &valor);
    }

    //// Lista comandos ////

    pub fn asignar_lista(&mut self, clave: String, valor: Vec<String>) {
        self.asignar(clave, ValorSlot::List(valor));
    }

    pub fn obtener_lista(&self, clave: String) -> Option<Vec<String>> {
        let slot_id = self.obtener_numero_slot(&clave);
        let slots_guard = self.slots.lock().ok()?;

        let slot = slots_guard.get(&slot_id)?;

        match slot.get_clave(&clave) {
            Some(ValorSlot::List(l)) => Some(l.clone()),
            _ => None,
        }
    }

    pub fn eliminar_lista(&mut self, clave: String) {
        self.eliminar(&clave);
    }

    pub fn existe_lista(&self, clave: String) -> bool {
        let slot_id = self.obtener_numero_slot(&clave);
        self.obtener_slot(slot_id)
            .and_then(|slot_map| match slot_map.get_clave(&clave) {
                Some(ValorSlot::List(_)) => Some(true),
                _ => None,
            })
            .unwrap_or(false)
    }

    pub fn agregar_a_lista_inicio(&mut self, clave: String, mut valores: Vec<String>) {
        let slot_id = self.obtener_numero_slot(&clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");
        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(ValorSlot::List(l)) = slot.get_clave_mut(&clave) {
                l.splice(0..0, valores.drain(..));
            } else {
                println!(
                    "Error: No se puede agregar al inicio de la lista de la clave '{}'",
                    clave
                );
            }
        } else {
            self.asignar(clave, ValorSlot::List(valores));
        }
    }

    pub fn agregar_a_lista_final(&mut self, clave: String, valores: Vec<String>) {
        let slot_id = self.obtener_numero_slot(&clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");
        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(ValorSlot::List(l)) = slot.get_clave_mut(&clave) {
                l.extend(valores);
            } else {
                println!(
                    "Error: No se puede agregar al final de la lista de la clave '{}'",
                    clave
                );
            }
        } else {
            self.asignar(clave, ValorSlot::List(valores));
        }
    }

    pub fn eliminar_de_lista_primero(&mut self, clave: String, count: usize) -> Vec<String> {
        let mut eliminados = Vec::new();
        let slot_id = self.obtener_numero_slot(&clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");
        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(ValorSlot::List(l)) = slot.get_clave_mut(&clave) {
                for _ in 0..count.min(l.len()) {
                    eliminados.push(l.remove(0));
                }
            } else {
                println!(
                    "Error: No se puede eliminar del inicio de la lista de la clave '{}'",
                    clave
                );
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }
        eliminados
    }

    pub fn eliminar_de_lista_ultimo(&mut self, clave: String, count: usize) -> Vec<String> {
        let mut eliminados = Vec::new();
        let slot_id = self.obtener_numero_slot(&clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");
        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(ValorSlot::List(l)) = slot.get_clave_mut(&clave) {
                for _ in 0..count.min(l.len()) {
                    eliminados.push(l.pop().unwrap());
                }
            } else {
                println!(
                    "Error: No se puede eliminar del final de la lista de la clave '{}'",
                    clave
                );
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }
        eliminados
    }

    pub fn obtener_largo_lista(&self, clave: String) -> Option<usize> {
        let slot_id = self.obtener_numero_slot(&clave);
        let slots_guard = self.slots.lock().expect("Failed to lock slots mutex");

        if let Some(slot) = slots_guard.get(&slot_id) {
            if let Some(ValorSlot::List(l)) = slot.get_clave(&clave) {
                return Some(l.len());
            } else {
                println!("Error: La clave '{}' no es una lista", clave);
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }

        None
    }

    pub fn obtener_lista_en_rangos(
        &self,
        clave: String,
        inicio: usize,
        fin: usize,
    ) -> Option<Vec<String>> {
        let slot_id = self.obtener_numero_slot(&clave);
        let slots_guard = self.slots.lock().expect("Failed to lock slots mutex");

        if let Some(slot) = slots_guard.get(&slot_id) {
            if let Some(ValorSlot::List(l)) = slot.get_clave(&clave) {
                if inicio < l.len() && fin <= l.len() && inicio < fin {
                    return Some(l[inicio..fin].to_vec());
                } else {
                    println!(
                        "Error: Rangos inválidos para la clave '{}', inicio: {}, fin: {}",
                        clave, inicio, fin
                    );
                }
            } else {
                println!("Error: La clave '{}' no es una lista", clave);
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }

        None
    }

    /// Set comandos //
    pub fn asignar_set(&mut self, clave: String, valor: HashSet<String>) {
        self.asignar(clave, ValorSlot::Set(valor));
    }

    pub fn obtener_set(&self, clave: String) -> Option<HashSet<String>> {
        let slot_id = self.obtener_numero_slot(&clave);
        let slots_guard = self.slots.lock().ok()?;

        let slot = slots_guard.get(&slot_id)?;

        match slot.get_clave(&clave) {
            Some(ValorSlot::Set(s)) => Some(s.clone()),
            _ => None,
        }
    }
    pub fn agregar_a_set(&mut self, clave: String, valor: Vec<String>) {
        let slot_id = self.obtener_numero_slot(&clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");
        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(ValorSlot::Set(s)) = slot.get_clave_mut(&clave) {
                for elemento in valor {
                    if s.contains(&elemento) {
                        println!(
                            "Error: El valor ya existe en el set de la clave '{}'",
                            clave
                        );
                    } else {
                        s.insert(elemento);
                    }
                }
            } else {
                println!("Error: No se puede agregar al set de la clave '{}'", clave);
            }
        } else {
            self.asignar(clave, ValorSlot::Set(HashSet::from_iter(valor)));
        }
    }

    pub fn eliminar_del_set(&mut self, clave: String, valor: Vec<String>) {
        let slot_id = self.obtener_numero_slot(&clave);
        let mut slots_guard = self.slots.lock().expect("Failed to lock slots mutex");
        if let Some(slot) = slots_guard.get_mut(&slot_id) {
            if let Some(ValorSlot::Set(s)) = slot.get_clave_mut(&clave) {
                for elemento in valor {
                    if s.remove(&elemento) {
                        // Elemento eliminado exitosamente
                    } else {
                        println!(
                            "Error: El valor no existe en el set de la clave '{}'",
                            clave
                        );
                    }
                }
            } else {
                println!(
                    "Error: No se puede eliminar del set de la clave '{}'",
                    clave
                );
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }
    }

    pub fn existe_set(&self, clave: String) -> bool {
        let slot_id = self.obtener_numero_slot(&clave);
        self.obtener_slot(slot_id)
            .and_then(|slot_map| match slot_map.get_clave(&clave) {
                Some(ValorSlot::Set(_)) => Some(true),
                _ => None,
            })
            .unwrap_or(false)
    }

    pub fn verifico_existente_en_set(&self, clave: String, valor: String) -> bool {
        let slot_id = self.obtener_numero_slot(&clave);
        if let Some(slot_map) = self.obtener_slot(slot_id) {
            if let Some(ValorSlot::Set(s)) = slot_map.get_clave(&clave) {
                return s.contains(&valor);
            }
        }
        false
    }

    pub fn obtener_cantidad_elementos_set(&self, clave: String) -> Option<usize> {
        let slot_id = self.obtener_numero_slot(&clave);
        let slots_guard = self.slots.lock().expect("Failed to lock slots mutex");

        if let Some(slot) = slots_guard.get(&slot_id) {
            if let Some(ValorSlot::Set(s)) = slot.get_clave(&clave) {
                return Some(s.len());
            } else {
                println!("Error: La clave '{}' no es un Set", clave);
            }
        } else {
            println!("Error: El slot {} no existe", slot_id);
        }

        None
    }
    /*
    /// Guarda el estado actual del `Manager` en un archivo en disco.
    ///
    /// Cada slot y sus claves se serializan en formato texto plano, usando el siguiente formato por línea:
    /// `slot_id|clave|tipo|valor`.
    ///
    /// - `String`: almacena el valor como está.
    /// - `List`: serializa la lista como elementos separados por comas.
    /// - `Set`: serializa el conjunto como elementos separados por comas.
    ///
    /// # Parámetros
    ///
    /// - `path`: ruta completa donde guardar el archivo.
    ///
    /// # Errores
    ///
    /// Retorna un `std::io::Error` si el archivo no puede ser creado o si falla al escribir.
    pub fn save_to_disk(&self, path: &str) -> std::io::Result<()> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);

        for (slot_id, claves) in &self.slots {
            for (clave, valor) in claves {
                match valor {
                    ValorSlot::String(s) => writeln!(writer, "{}|{}|String|{}", slot_id, clave, s)?,
                    ValorSlot::List(vec) => {
                        writeln!(writer, "{}|{}|List|{}", slot_id, clave, vec.join(","))?
                    }
                    ValorSlot::Set(set) => {
                        let joined = set.iter().cloned().collect::<Vec<_>>().join(",");
                        writeln!(writer, "{}|{}|Set|{}", slot_id, clave, joined)?
                    }
                }
            }
        }

        Ok(())
    }

    /// Carga el estado del `Manager` desde un archivo en disco.
    ///
    /// Lee línea por línea, parsea el formato `slot_id|clave|tipo|valor` y reconstruye la estructura interna.
    ///
    /// Si el archivo no existe, la función no hace nada y retorna `Ok(())`.
    ///
    /// # Parámetros
    ///
    /// - `path`: ruta completa del archivo a cargar.
    ///
    /// # Errores
    ///
    /// Retorna un `std::io::Error` si el archivo no puede ser abierto o leído.

    pub fn load_from_disk(&mut self, path: &str) -> std::io::Result<()> {
        if !Path::new(path).exists() {
            println!("Error path: {}", path);
            return Ok(());
        }

        println!("Path: {}", path);

        let file = File::open(path)?;
        let reader = BufReader::new(file);

        for line in reader.lines() {
            let line = line?;
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 4 {
                continue;
            }
            let slot_id: u16 = match parts[0].parse() {
                Ok(id) => id,
                Err(_) => continue,
            };
            let clave = parts[1].to_string();
            let tipo = parts[2];
            let valor = parts[3];

            let slot_map = self.slots.entry(slot_id).or_default();

            match tipo {
                "String" => {
                    slot_map.insert(clave, ValorSlot::String(valor.to_string()));
                }
                "List" => {
                    let lista = valor.split(',').map(|s| s.to_string()).collect();
                    slot_map.insert(clave, ValorSlot::List(lista));
                }
                "Set" => {
                    let conjunto = valor.split(',').map(|s| s.to_string()).collect();
                    slot_map.insert(clave, ValorSlot::Set(conjunto));
                }
                _ => continue,
            }
        }

        Ok(())
    }
    */
}

#[cfg(test)]
mod test {

    use super::*;
    //use std::fs::remove_file;

    //Test para los strings
    #[test]
    fn test_asignar() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_string(key).unwrap();
        assert_eq!(*value, "value1".to_string());
    }

    #[test]
    fn test_eliminar() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        manager.eliminar_string("key1".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_string(key);
        assert_eq!(value, None);
    }

    #[test]
    fn test_existe() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        let existe = manager.existe_string("key1".to_string());
        assert!(existe)
    }

    #[test]
    fn test_no_existe() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        let existe = manager.existe_string("key2".to_string());
        assert!(!existe)
    }

    #[test]
    fn test_incremetar() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "5".to_string());
        manager.incrementar_string("key1".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_string(key).unwrap();
        assert_eq!(*value, "6".to_string());
    }

    #[test]
    fn test_decrementar() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "5".to_string());
        manager.decrementar_string("key1".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_string(key).unwrap();
        assert_eq!(*value, "4".to_string());
    }

    #[test]
    fn test_incremetar_no_numero() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        manager.incrementar_string("key1".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_string(key).unwrap();
        assert_eq!(*value, "value1".to_string());
    }

    #[test]
    fn test_decrementar_no_numero() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        manager.decrementar_string("key1".to_string());
        let key = "key1".to_string();

        let value = manager.obtener_string(key).unwrap();
        assert_eq!(*value, "value1".to_string());
    }

    #[test]
    fn test_anidar() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        manager.anidar_string("key1".to_string(), "value2".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_string(key).unwrap();
        assert_eq!(*value, "value1 value2".to_string());
    }
    #[test]
    fn test_anidar_no_existe() {
        let mut manager = Manager::new();
        manager.asignar_string("key1".to_string(), "value1".to_string());
        manager.anidar_string("key2".to_string(), "value2".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_string(key).unwrap();
        assert_eq!(*value, "value1".to_string());
    }

    //Test para las list
    #[test]
    fn test_asignar_lista() {
        let mut manager = Manager::new();
        manager.asignar_lista("key1".to_string(), vec!["value1".to_string()]);
        let value = manager.obtener_lista("key1".to_string()).unwrap();
        assert_eq!(*value, vec!["value1".to_string()]);
    }

    #[test]
    fn test_eliminar_lista() {
        let mut manager = Manager::new();
        manager.asignar_lista("key1".to_string(), vec!["value1".to_string()]);
        manager.eliminar_lista("key1".to_string());
        let value = manager.obtener_lista("key1".to_string());
        assert_eq!(value, None);
    }

    #[test]
    fn test_existe_lista() {
        let mut manager = Manager::new();
        manager.asignar_lista("key1".to_string(), vec!["value1".to_string()]);
        let existe = manager.existe_lista("key1".to_string());
        assert!(existe)
    }

    #[test]
    fn test_no_existe_lista() {
        let mut manager = Manager::new();
        manager.asignar_lista("key1".to_string(), vec!["value1".to_string()]);
        let existe = manager.existe_lista("key2".to_string());
        assert!(!existe)
    }

    #[test]
    fn test_agregar_a_lista_final() {
        let mut manager = Manager::new();
        manager.asignar_lista("key1".to_string(), vec!["value1".to_string()]);
        manager.agregar_a_lista_final("key1".to_string(), vec!["value2".to_string()]);
        let value = manager.obtener_lista("key1".to_string()).unwrap();
        assert_eq!(*value, vec!["value1".to_string(), "value2".to_string()]);
    }

    #[test]
    fn test_agregar_a_lista_inicio() {
        let mut manager = Manager::new();
        manager.asignar_lista("key1".to_string(), vec!["value1".to_string()]);
        manager.agregar_a_lista_inicio("key1".to_string(), vec!["value2".to_string()]);
        let value = manager.obtener_lista("key1".to_string()).unwrap();
        assert_eq!(*value, vec!["value2".to_string(), "value1".to_string()]);
    }

    #[test]
    fn test_eliminar_de_lista_primero() {
        let mut manager = Manager::new();
        manager.asignar_lista(
            "key1".to_string(),
            vec!["value1".to_string(), "value2".to_string()],
        );
        manager.eliminar_de_lista_primero("key1".to_string(), 1);

        let value = manager.obtener_lista("key1".to_string()).unwrap();
        assert_eq!(*value, vec!["value2".to_string()]);
    }

    #[test]
    fn test_eliminar_de_lista_ultimo() {
        let mut manager = Manager::new();
        manager.asignar_lista(
            "key1".to_string(),
            vec!["value1".to_string(), "value2".to_string()],
        );
        manager.eliminar_de_lista_ultimo("key1".to_string(), 1);

        let value = manager.obtener_lista("key1".to_string()).unwrap();
        assert_eq!(*value, vec!["value1".to_string()]);
    }

    #[test]
    fn test_eliminar_de_lista_primero_dos_elementos() {
        let mut manager = Manager::new();
        manager.asignar_lista(
            "key1".to_string(),
            vec!["value1".to_string(), "value2".to_string()],
        );
        manager.eliminar_de_lista_primero("key1".to_string(), 2);

        let value = manager.obtener_lista("key1".to_string());
        assert_eq!(value, Some(vec![]));
    }

    #[test]
    fn test_obtener_largo_lista() {
        let mut manager = Manager::new();
        manager.asignar_lista(
            "key1".to_string(),
            vec!["value1".to_string(), "value2".to_string()],
        );
        let value = manager.obtener_largo_lista("key1".to_string()).unwrap();
        assert_eq!(value, 2);
    }

    #[test]
    fn test_obtener_lista_en_rangos() {
        let mut manager = Manager::new();
        manager.asignar_lista(
            "key1".to_string(),
            vec![
                "value1".to_string(),
                "value2".to_string(),
                "value3".to_string(),
            ],
        );
        let value = manager
            .obtener_lista_en_rangos("key1".to_string(), 0, 2)
            .unwrap();
        assert_eq!(*value, vec!["value1".to_string(), "value2".to_string()]);
    }

    //Test para los sets
    #[test]
    fn test_asignar_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        manager.asignar_set("key1".to_string(), set);
        let value = manager.obtener_set("key1".to_string()).unwrap();
        assert_eq!(value, HashSet::from(["value1".to_string()]));
    }
    #[test]
    fn test_eliminar_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        manager.asignar_set("key1".to_string(), set);
        manager.eliminar_lista("key1".to_string());
        let key = "key1".to_string();
        let value = manager.obtener_set(key);
        assert_eq!(value, None);
    }

    #[test]
    fn test_existe_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        manager.asignar_set("key1".to_string(), set);
        let existe = manager.existe_set("key1".to_string());
        assert!(existe)
    }

    #[test]
    fn test_agregar_a_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        manager.asignar_set("key1".to_string(), set);
        manager.agregar_a_set("key1".to_string(), vec!["value2".to_string()]);
        let key = "key1".to_string();
        let value = manager.obtener_set(key).unwrap();
        assert_eq!(
            value,
            HashSet::from(["value1".to_string(), "value2".to_string()])
        );
    }

    #[test]
    fn test_agregar_elementos_a_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        manager.asignar_set("key1".to_string(), set);
        manager.agregar_a_set("key1".to_string(), vec!["value2".to_string()]);
        manager.agregar_a_set("key1".to_string(), vec!["value3".to_string()]);
        let key = "key1".to_string();
        let value = manager.obtener_set(key).unwrap();
        assert_eq!(
            value,
            HashSet::from([
                "value1".to_string(),
                "value2".to_string(),
                "value3".to_string()
            ])
        );
    }

    #[test]
    fn test_eliminar_del_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        set.insert("value2".to_string());
        manager.asignar_set("key1".to_string(), set);
        manager.eliminar_del_set("key1".to_string(), vec!["value1".to_string()]);
        let value = manager.obtener_set("key1".to_string()).unwrap();
        assert_eq!(value, HashSet::from(["value2".to_string()]));
    }

    #[test]
    fn test_eliminar_del_set_no_existe() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        manager.asignar_set("key1".to_string(), set);
        manager.eliminar_del_set("key1".to_string(), vec!["value2".to_string()]);
        let value = manager.obtener_set("key1".to_string()).unwrap();
        assert_eq!(value, HashSet::from(["value1".to_string()]));
    }

    #[test]
    fn test_verifico_existente_en_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        manager.asignar_set("key1".to_string(), set);
        let existe = manager.verifico_existente_en_set("key1".to_string(), "value1".to_string());
        assert!(existe)
    }

    #[test]
    fn test_cantidad_elementos_set() {
        let mut manager = Manager::new();
        let mut set = HashSet::new();
        set.insert("value1".to_string());
        set.insert("value2".to_string());
        manager.asignar_set("key1".to_string(), set);
        let cantidad = manager
            .obtener_cantidad_elementos_set("key1".to_string())
            .unwrap();
        assert_eq!(cantidad, 2);
    }

    //Test para probar el save y load
    /*
    #[test]
    fn test_save_y_load() {
        let path = "test_data.rdb";
        let mut manager = Manager::new();

        manager.asignar_string("nombre".to_string(), "Franz".to_string());
        manager.asignar_string("proyecto".to_string(), "Rustidocs".to_string());
        manager.asignar_string("grupo".to_string(), "Rustlers".to_string());

        manager.save_to_disk(path).unwrap();

        let mut nuevo_manager = Manager::new();
        nuevo_manager.load_from_disk(path).unwrap();
        /*
        assert_eq!(
            nuevo_manager.obtener_string("nombre".to_string()),
            Some(&"Franz".to_string())
        );
        assert_eq!(
            nuevo_manager.obtener_string("proyecto".to_string()),
            Some(&"Rustidocs".to_string())
        );
        assert_eq!(
            nuevo_manager.obtener_string("grupo".to_string()),
            Some(&"Rustlers".to_string())
        );
        */
        // Limpieza del archivo
        remove_file(path).unwrap();
    }

    #[test]
    fn test_save_y_load_lista() {
        let path = "test_data_lista.rdb";
        let mut manager = Manager::new();

        manager.asignar_lista(
            "colores".to_string(),
            vec!["rojo".to_string(), "azul".to_string()],
        );

        manager.save_to_disk(path).unwrap();

        let mut nuevo_manager = Manager::new();
        nuevo_manager.load_from_disk(path).unwrap();

        assert_eq!(
            nuevo_manager.obtener_lista("colores".to_string()),
            Some(&vec!["rojo".to_string(), "azul".to_string()])
        );

        remove_file(path).unwrap();
    }

    #[test]
    fn test_save_y_load_set() {
        let path = "test_data_set.rdb";
        let mut manager = Manager::new();

        let mut set = HashSet::new();
        set.insert("admin".to_string());
        set.insert("user".to_string());
        manager.asignar_set("roles".to_string(), set.clone());

        manager.save_to_disk(path).unwrap();

        let mut nuevo_manager = Manager::new();
        nuevo_manager.load_from_disk(path).unwrap();
        let roles = "roles".to_string();

        assert_eq!(nuevo_manager.obtener_set(&roles), Some(&set));

        remove_file(path).unwrap();
    }

    #[test]
    fn test_load_de_un_archivo_no_existente() {
        let mut manager = Manager::new();
        // No debería fallar, simplemente no hace nada.
        assert!(manager.load_from_disk("archivo_que_no_existe.rdb").is_ok());
    }

    #[test]
    fn test_save_y_load_vacio() {
        let path = "test_data_vacio.rdb";
        let manager = Manager::new();

        manager.save_to_disk(path).unwrap();

        let mut nuevo_manager = Manager::new();
        nuevo_manager.load_from_disk(path).unwrap();

        assert_eq!(nuevo_manager.slots.len(), 0);

        remove_file(path).unwrap();
    }

    #[test]
    fn test_save_y_load_combinado() {
        let path = "test_data_combinado.rdb";
        let mut manager = Manager::new();

        manager.asignar_string("nombre".to_string(), "Franz".to_string());
        manager.asignar_lista("colores".to_string(), vec!["verde".to_string()]);
        let mut set = HashSet::new();
        set.insert("dev".to_string());
        manager.asignar_set("roles".to_string(), set.clone());

        manager.save_to_disk(path).unwrap();

        let mut nuevo_manager = Manager::new();
        nuevo_manager.load_from_disk(path).unwrap();
        /*
        assert_eq!(
            nuevo_manager.obtener_string("nombre".to_string()),
            Some(&"Franz".to_string())
        );
        */
        assert_eq!(
            nuevo_manager.obtener_lista("colores".to_string()),
            Some(&vec!["verde".to_string()])
        );
        let roles = "roles".to_string();
        assert_eq!(nuevo_manager.obtener_set(&roles), Some(&set));

        remove_file(path).unwrap();
    }
    */
}
