use std::marker::PhantomData;

use borsh::{BorshDeserialize, BorshSerialize};
use serde::{Deserialize, Serialize};

// serializer just needs to know how to turn data into bytes and back
trait Serializer {
    fn to_bytes<T>(value: &T) -> Result<Vec<u8>, String>
    where
        T: Serialize + BorshSerialize;

    fn from_bytes<T>(bytes: &[u8]) -> Result<T, String>
    where
        T: for<'a> Deserialize<'a> + BorshDeserialize;
}

// They're just empty structs, they don't hold any state.
// They only exist so we can pick which format to use at the type level.

struct Borsh;
struct Bincode;
struct Json;

// Borsh: compact binary format used a lot in ⚡ Solana ⚡
impl Serializer for Borsh {
    fn to_bytes<T>(value: &T) -> Result<Vec<u8>, String>
    where
        T: Serialize + BorshSerialize,
    {
        borsh::to_vec(value).map_err(|e| e.to_string())
    }

    fn from_bytes<T>(bytes: &[u8]) -> Result<T, String>
    where
        T: for<'a> Deserialize<'a> + BorshDeserialize,
    {
        T::try_from_slice(bytes).map_err(|e| e.to_string())
    }
}

// Bincode another binary format, works with serde
impl Serializer for Bincode {
    fn to_bytes<T>(value: &T) -> Result<Vec<u8>, String>
    where
        T: Serialize + BorshSerialize,
    {
        bincode::serialize(value).map_err(|e| e.to_string())
    }

    fn from_bytes<T>(bytes: &[u8]) -> Result<T, String>
    where
        T: for<'a> Deserialize<'a> + BorshDeserialize,
    {
        bincode::deserialize(bytes).map_err(|e| e.to_string())
    }
}

// Json? boring and slow on wire AF (use protos)
impl Serializer for Json {
    fn to_bytes<T>(value: &T) -> Result<Vec<u8>, String>
    where
        T: Serialize + BorshSerialize,
    {
        serde_json::to_vec(value).map_err(|e| e.to_string())
    }

    fn from_bytes<T>(bytes: &[u8]) -> Result<T, String>
    where
        T: for<'a> Deserialize<'a> + BorshDeserialize,
    {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }
}

/*
 Generic storage container
    - Holds the serialized bytes and knows which type T and serializer S it works with.
    - PhantomData tells the compiler "hey, we care about T and S even though we only store bytes"
 */
struct Storage<T, S>
where
    T: Serialize + for<'a> Deserialize<'a> + BorshSerialize + BorshDeserialize,
    S: Serializer,
{
    data: Option<Vec<u8>>,
    _marker: PhantomData<(T, S)>,
}

impl<T, S> Storage<T, S>
where
    T: Serialize + for<'a> Deserialize<'a> + BorshSerialize + BorshDeserialize,
    S: Serializer,
{
    // create a new empty storage (we don't need to keep the serializer around,
    // it has no state — the type S is enough)
    fn new(_serializer: S) -> Self {
        Storage {
            data: None,
            _marker: PhantomData,
        }
    }

    // serialize the value and stash the bytes
    fn save(&mut self, value: &T) -> Result<(), String> {
        let bytes = S::to_bytes(value)?;
        self.data = Some(bytes);
        Ok(())
    }

    // pull the bytes back out and deserialize
    fn load(&self) -> Result<T, String> {
        match &self.data {
            Some(bytes) => S::from_bytes(bytes),
            None => Err("no data stored yet".to_string()),
        }
    }

    // simple check: do we have anything saved?
    fn has_data(&self) -> bool {
        self.data.is_some()
    }

    // get the size of the serialized data
    fn size(&self) -> usize {
        match &self.data {
            Some(bytes) => bytes.len(),
            None => 0,
        }
    }
}

// ******************************************************
//                   UNIT Test 
// *****************************************************
// Derives everything we need for all three serializers
#[derive(Debug, PartialEq, Serialize, Deserialize, BorshSerialize, BorshDeserialize)]
struct Person {
    name: String,
    age: u32,
    cohort: String,
    capstone: String,
}

fn main() {
    let person = Person {
        name: "DanG".to_string(),
        age: 30,
        cohort: "ADV-SVM Q2-26".to_string(),
        capstone: "Onchain order book - accelerate Q1-26".to_string(),
    };

    // try each serializer and print the result
    let mut borsh_storage = Storage::new(Borsh);
    borsh_storage.save(&person).unwrap();
    let loaded: Person = borsh_storage.load().unwrap();
    println!("Borsh   -> {:?}", loaded);

    let mut bincode_storage = Storage::new(Bincode);
    bincode_storage.save(&person).unwrap();
    let loaded: Person = bincode_storage.load().unwrap();
    println!("Bincode -> {:?}", loaded);

    let mut json_storage = Storage::new(Json);
    json_storage.save(&person).unwrap();
    let loaded: Person = json_storage.load().unwrap();
    println!("Json    -> {:?}", loaded);

    // compare how many bytes each format uses
    println!("\n--- serialized size comparison ---");
    println!("Borsh   : {} bytes", borsh_storage.size());
    println!("Bincode : {} bytes", bincode_storage.size());
    println!("Json    : {} bytes", json_storage.size());
}


#[cfg(test)]
mod tests {
    use super::*;

    // helper: build a person we can reuse across tests
    fn sample_person() -> Person {
        Person {
            name: "André".to_string(),
            age: 30,
            cohort: "ADV-SVM Q2-26".to_string(),
            capstone: "Onchain order book - accelerate Q1-26".to_string(),
        }
    }

    #[test]
    fn borsh_save_and_load() {
        let person = sample_person();
        let mut storage = Storage::new(Borsh);

        // nothing stored yet
        assert!(!storage.has_data());

        storage.save(&person).unwrap();
        assert!(storage.has_data());

        let loaded = storage.load().unwrap();
        assert_eq!(person, loaded);
    }

    #[test]
    fn bincode_save_and_load() {
        let person = sample_person();
        let mut storage = Storage::new(Bincode);

        assert!(!storage.has_data());

        storage.save(&person).unwrap();
        assert!(storage.has_data());

        let loaded = storage.load().unwrap();
        assert_eq!(person, loaded);
    }

    #[test]
    fn json_save_and_load() {
        let person = sample_person();
        let mut storage = Storage::new(Json);

        assert!(!storage.has_data());

        storage.save(&person).unwrap();
        assert!(storage.has_data());

        let loaded = storage.load().unwrap();
        assert_eq!(person, loaded);
    }

    #[test]
    fn load_without_save_fails() {
        let storage: Storage<Person, Borsh> = Storage::new(Borsh);
        let result = storage.load();
        assert!(result.is_err());
    }
}
