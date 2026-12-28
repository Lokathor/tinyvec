#![cfg(all(feature = "alloc", feature = "borsh"))]
#![forbid(unsafe_code)]

use borsh::{BorshDeserialize, BorshSerialize};
use tinyvec::{tiny_vec, TinyVec};

fn input(count: u64, payload: &[u8]) -> Vec<u8> {
  let mut bytes = count.to_le_bytes().to_vec();
  bytes.extend_from_slice(payload);
  bytes
}

#[test]
fn nonempty_unit_elements_are_rejected() {
  let bytes = input(1, &[]);
  let mut reader = bytes.as_slice();
  let result = TinyVec::<[(); 1]>::deserialize_reader(&mut reader);
  assert_eq!(result.unwrap_err().kind(), borsh::io::ErrorKind::InvalidData);
  assert!(reader.is_empty());
}

#[test]
fn nonempty_boxed_unit_elements_are_rejected() {
  let bytes = input(1, &[]);
  let mut reader = bytes.as_slice();
  let result = TinyVec::<[Box<()>; 1]>::deserialize_reader(&mut reader);
  assert_eq!(result.unwrap_err().kind(), borsh::io::ErrorKind::InvalidData);
  assert!(reader.is_empty());
}

#[test]
fn empty_zero_byte_collections_preserve_following_input() {
  let bytes = input(0, &[41]);
  let mut reader = bytes.as_slice();
  assert!(TinyVec::<[(); 1]>::deserialize_reader(&mut reader)
    .unwrap()
    .is_empty());
  assert_eq!(reader, &[41]);

  let mut reader = bytes.as_slice();
  assert!(TinyVec::<[Box<()>; 1]>::deserialize_reader(&mut reader)
    .unwrap()
    .is_empty());
  assert_eq!(reader, &[41]);
}

#[test]
fn ordinary_u8_elements_preserve_eight_byte_count_and_cursor() {
  let value: TinyVec<[u8; 1]> = tiny_vec!([u8; 1] => 7, 9);
  let mut encoded = Vec::new();
  value.serialize(&mut encoded).unwrap();
  assert_eq!(encoded, input(2, &[7, 9]));
  encoded.push(41);
  let mut reader = encoded.as_slice();
  let decoded = TinyVec::<[u8; 1]>::deserialize_reader(&mut reader).unwrap();
  assert_eq!(decoded, value);
  assert_eq!(reader, &[41]);
}

#[test]
fn ordinary_u32_elements_round_trip() {
  let value: TinyVec<[u32; 1]> = tiny_vec!([u32; 1] => 0x0102_0304, 7);
  let mut encoded = Vec::new();
  value.serialize(&mut encoded).unwrap();
  assert_eq!(&encoded[..8], &2u64.to_le_bytes());
  assert_eq!(&encoded[8..12], &0x0102_0304u32.to_le_bytes());
  let mut reader = encoded.as_slice();
  let decoded = TinyVec::<[u32; 1]>::deserialize_reader(&mut reader).unwrap();
  assert_eq!(decoded, value);
  assert!(reader.is_empty());
}

#[test]
fn item_errors_are_forwarded() {
  let mut empty = &[][..];
  let expected = u8::deserialize_reader(&mut empty).unwrap_err();
  let bytes = input(2, &[7]);
  let mut reader = bytes.as_slice();
  let error = TinyVec::<[u8; 1]>::deserialize_reader(&mut reader).unwrap_err();
  assert_eq!(error.kind(), expected.kind());
  assert_eq!(error.to_string(), expected.to_string());
  assert!(reader.is_empty());

  let mut partial = &[1, 2][..];
  let expected = u32::deserialize_reader(&mut partial).unwrap_err();
  let bytes = input(1, &[1, 2]);
  let mut reader = bytes.as_slice();
  let error = TinyVec::<[u32; 1]>::deserialize_reader(&mut reader).unwrap_err();
  assert_eq!(error.kind(), expected.kind());
  assert_eq!(error.to_string(), expected.to_string());
  assert!(reader.is_empty());
}

#[test]
fn serialization_of_nonempty_unit_remains_a_documented_rejection() {
  let value: TinyVec<[(); 1]> = tiny_vec!([(); 1] => ());
  let mut encoded = Vec::new();
  value.serialize(&mut encoded).unwrap();
  assert_eq!(encoded, 1u64.to_le_bytes());
  let mut reader = encoded.as_slice();
  let error = TinyVec::<[(); 1]>::deserialize_reader(&mut reader).unwrap_err();
  assert_eq!(error.kind(), borsh::io::ErrorKind::InvalidData);
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
  Leaf(u8),
  Branch(TinyVec<[Box<Node>; 1]>),
}

impl Default for Node {
  fn default() -> Self {
    Self::Leaf(0)
  }
}

impl BorshSerialize for Node {
  fn serialize<W: borsh::io::Write>(
    &self, writer: &mut W,
  ) -> borsh::io::Result<()> {
    match self {
      Self::Leaf(value) => {
        0u8.serialize(writer)?;
        value.serialize(writer)
      }
      Self::Branch(children) => {
        1u8.serialize(writer)?;
        children.serialize(writer)
      }
    }
  }
}

impl BorshDeserialize for Node {
  fn deserialize_reader<R: borsh::io::Read>(
    reader: &mut R,
  ) -> borsh::io::Result<Self> {
    match u8::deserialize_reader(reader)? {
      0 => Ok(Self::Leaf(u8::deserialize_reader(reader)?)),
      1 => Ok(Self::Branch(TinyVec::deserialize_reader(reader)?)),
      _ => Err(borsh::io::Error::new(
        borsh::io::ErrorKind::InvalidData,
        "invalid node tag",
      )),
    }
  }
}

#[test]
fn finite_recursive_schema_uses_a_stable_reader_type() {
  let children: TinyVec<[Box<Node>; 1]> =
    tiny_vec!([Box<Node>; 1] => Box::new(Node::Leaf(7)));
  let value: TinyVec<[Box<Node>; 1]> =
    tiny_vec!([Box<Node>; 1] => Box::new(Node::Branch(children)));
  let mut encoded = Vec::new();
  value.serialize(&mut encoded).unwrap();
  let mut reader = encoded.as_slice();
  let decoded =
    TinyVec::<[Box<Node>; 1]>::deserialize_reader(&mut reader).unwrap();
  assert_eq!(decoded, value);
  assert!(reader.is_empty());
}
