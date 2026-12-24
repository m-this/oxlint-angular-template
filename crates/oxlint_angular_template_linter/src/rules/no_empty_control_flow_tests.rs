//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r"@if (a) {
    1
  } @else if (b) {
    2
  } @else {
    3
  }",
    r"@if (a) {
    <!-- a -->
  } @else if (b) {
    <!-- b -->
  } @else {
    <!-- c -->
  }",
    r"@if (a) {
     &nbsp;
  } @else if (b) {
     &nbsp;
  } @else {
     &nbsp;
  }",
    r"@for (item of items; track item.id) {
    1
  } @empty {
    2
  }",
    r"@for (item of items; track item.id) {
    <!-- a -->
  } @empty {
    <!-- b -->
  }",
    r"@for (item of items; track item.id) {
    &nbsp;
  } @empty {
    &nbsp;
  }",
    r"@switch (condition) {
    @case (a) {
      1
    }
    @default {
      2
    }
  }",
    r"@switch (condition) {
    @case (a) {
      <!-- a -->
    }
    @default {
      <!-- b -->
    }
  }",
    r"@switch (condition) {
    @case (a) {
      &nbsp;
    }
    @default {
      &nbsp;
    }
  }",
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-empty-control-flow", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r"@if (a) {} @else if (b) {
  2
} @else {
  3
}",
    r"@if (a) {
} @else if (b) {
  2
} @else {
  3
}",
    r"@if (a) {
  1
} @else if (b) {} @else {
  3
}",
    r"@if (a) {
  1
} @else if (b) {
} @else {
  3
}",
    r"@if (a) {
  1
} @else if (b) {
  2
} @else {}",
    r"@if (a) {
  1
} @else if (b) {
  2
} @else {
}",
    r"@for (item of items; track item.id) {} @empty {
  2
}",
    r"@for (item of items; track item.id) {
} @empty {
  2
}",
    r"@for (item of items; track item.id) {
  1
} @empty {}",
    r"@for (item of items; track item.id) {
  1
} @empty {
}",
    "@switch (condition) {}",
    r"@switch (condition) {
}",
    r"@switch (condition) {
  @case (a) {}
  @default {
    2
  }
}",
    r"@switch (condition) {
  @case (a) {
  }
  @default {
    2
  }
}",
    r"@switch (condition) {
  @case (a) {
    1
  }
  @default {}
}",
    r"@switch (condition) {
  @case (a) {
    1
  }
  @default {
  }
}",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-empty-control-flow", ""), INVALID_DEFAULT));
}
