# The Cap'n Proto schema of the benchmark data.
#
# The points of a triangle are groups, which is how a Cap'n Proto schema stores a nested record
# inline. An optional number is a union with a void case, & a map is a list of entries.

@0xd4c9a1b7e6f30a52;

enum Role {
  guest @0;
  member @1;
  admin @2;
}

struct Small {
  id @0 :UInt64;
  userId @1 :UInt32;
  created @2 :Int64;
  name @3 :Text;
  email @4 :Text;
  role @5 :Role;
  active @6 :Bool;
  age :union {
    none @7 :Void;
    some @8 :UInt32;
  }
}

struct LogEntry {
  timestamp @0 :Int64;
  address @1 :Text;
  method @2 :Text;
  path @3 :Text;
  status @4 :UInt16;
  size @5 :UInt32;
  userAgent @6 :Text;
}

struct Log {
  entries @0 :List(LogEntry);
}

struct Triangle {
  v0 :group {
    x @0 :Float32;
    y @1 :Float32;
    z @2 :Float32;
  }
  v1 :group {
    x @3 :Float32;
    y @4 :Float32;
    z @5 :Float32;
  }
  v2 :group {
    x @6 :Float32;
    y @7 :Float32;
    z @8 :Float32;
  }
  normal :group {
    x @9 :Float32;
    y @10 :Float32;
    z @11 :Float32;
  }
}

struct Mesh {
  triangles @0 :List(Triangle);
}

struct Address {
  street @0 :Text;
  city @1 :Text;
  zip @2 :Text;
  country @3 :Text;
}

struct Customer {
  id @0 :UInt64;
  name @1 :Text;
  email @2 :Text;
  address @3 :Address;
}

struct LineItem {
  sku @0 :Text;
  description @1 :Text;
  quantity @2 :UInt32;
  unitPrice @3 :Int64;
  discount :union {
    none @4 :Void;
    some @5 :UInt32;
  }
}

struct Attribute {
  key @0 :Text;
  value @1 :Text;
}

enum Status {
  pending @0;
  paid @1;
  shipped @2;
  cancelled @3;
}

struct Card {
  network @0 :Text;
  last4 @1 :UInt16;
}

struct Order {
  id @0 :UInt64;
  customer @1 :Customer;
  items @2 :List(LineItem);
  attributes @3 :List(Attribute);
  status @4 :Status;
  payment :union {
    card @5 :Card;
    bank @6 :Text;
    cash @7 :Int64;
  }
  created @8 :Int64;
  notes :union {
    none @9 :Void;
    some @10 :Text;
  }
}

struct Wide {
  f01 :union {
    none @0 :Void;
    some @1 :UInt32;
  }
  f02 :union {
    none @2 :Void;
    some @3 :UInt32;
  }
  f03 :union {
    none @4 :Void;
    some @5 :UInt32;
  }
  f04 :union {
    none @6 :Void;
    some @7 :UInt32;
  }
  f05 :union {
    none @8 :Void;
    some @9 :UInt32;
  }
  f06 :union {
    none @10 :Void;
    some @11 :UInt32;
  }
  f07 :union {
    none @12 :Void;
    some @13 :UInt32;
  }
  f08 :union {
    none @14 :Void;
    some @15 :UInt32;
  }
  f09 :union {
    none @16 :Void;
    some @17 :UInt32;
  }
  f10 :union {
    none @18 :Void;
    some @19 :UInt32;
  }
  f11 :union {
    none @20 :Void;
    some @21 :UInt32;
  }
  f12 :union {
    none @22 :Void;
    some @23 :UInt32;
  }
  f13 :union {
    none @24 :Void;
    some @25 :UInt32;
  }
  f14 :union {
    none @26 :Void;
    some @27 :UInt32;
  }
  f15 :union {
    none @28 :Void;
    some @29 :UInt32;
  }
  f16 :union {
    none @30 :Void;
    some @31 :UInt32;
  }
  f17 :union {
    none @32 :Void;
    some @33 :UInt32;
  }
  f18 :union {
    none @34 :Void;
    some @35 :UInt32;
  }
  f19 :union {
    none @36 :Void;
    some @37 :UInt32;
  }
  f20 :union {
    none @38 :Void;
    some @39 :UInt32;
  }
  f21 :union {
    none @40 :Void;
    some @41 :UInt32;
  }
  f22 :union {
    none @42 :Void;
    some @43 :UInt32;
  }
  f23 :union {
    none @44 :Void;
    some @45 :UInt32;
  }
  f24 :union {
    none @46 :Void;
    some @47 :UInt32;
  }
  f25 :union {
    none @48 :Void;
    some @49 :UInt32;
  }
  f26 :union {
    none @50 :Void;
    some @51 :UInt32;
  }
  f27 :union {
    none @52 :Void;
    some @53 :UInt32;
  }
  f28 :union {
    none @54 :Void;
    some @55 :UInt32;
  }
  f29 :union {
    none @56 :Void;
    some @57 :UInt32;
  }
  f30 :union {
    none @58 :Void;
    some @59 :UInt32;
  }
  f31 :union {
    none @60 :Void;
    some @61 :UInt32;
  }
  f32 :union {
    none @62 :Void;
    some @63 :UInt32;
  }
}

# The pipeline: the inputs, & the summary built from one.

enum Kind {
  click @0;
  visit @1;
  buy @2;
}

struct Tiny {
  id :union { none @0 :Void; some @1 :UInt64; }
  name @2 :Text;
  count :union { none @3 :Void; some @4 :UInt32; }
}

struct Event {
  id :union { none @0 :Void; some @1 :UInt64; }
  user @2 :Text;
  kind :union { none @3 :Void; some @4 :Kind; }
  count :union { none @5 :Void; some @6 :UInt32; }
  page @7 :Text;
  price :union { none @8 :Void; some @9 :Int64; }
  region @10 :Text;
  flags :union { none @11 :Void; some @12 :UInt32; }
}

struct Profile {
  id :union { none @0 :Void; some @1 :UInt64; }
  name @2 :Text;
  email @3 :Text;
  age :union { none @4 :Void; some @5 :UInt32; }
  country @6 :Text;
  city @7 :Text;
  score :union { none @8 :Void; some @9 :Int64; }
  level :union { none @10 :Void; some @11 :UInt32; }
  created :union { none @12 :Void; some @13 :Int64; }
  updated :union { none @14 :Void; some @15 :Int64; }
  plan :union { none @16 :Void; some @17 :Kind; }
  visits :union { none @18 :Void; some @19 :UInt32; }
  spent :union { none @20 :Void; some @21 :Int64; }
  referrer @22 :Text;
  lang @23 :Text;
  active :union { none @24 :Void; some @25 :Bool; }
}

struct Summary {
  id :union { none @0 :Void; some @1 :UInt64; }
  user @2 :Text;
  label @3 :Text;
  total :union { none @4 :Void; some @5 :Int64; }
  count :union { none @6 :Void; some @7 :UInt32; }
  kind :union { none @8 :Void; some @9 :Kind; }
  region @10 :Text;
}
