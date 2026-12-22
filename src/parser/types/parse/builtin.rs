use super::*;

impl Parser {
    pub(super) fn parse_builtin_type(&mut self) -> Result<Type, CompileError> {
        let ty = match self.peek() {
            TokenKind::KwVoid => {
                self.advance();
                Type::Void
            }
            TokenKind::KwBool => {
                self.advance();
                Type::Bool
            }
            TokenKind::KwChar => {
                self.advance();
                Type::Char
            }
            TokenKind::KwInt => {
                self.advance();
                Type::Int
            }
            TokenKind::KwShort => {
                self.advance();
                if self.peek() == &TokenKind::KwInt {
                    self.advance();
                }
                Type::Short
            }
            TokenKind::KwLong => {
                self.advance();
                if self.peek() == &TokenKind::KwDouble {
                    self.advance();
                    Type::LongDouble
                } else if self.peek() == &TokenKind::KwLong {
                    self.advance();
                    if self.peek() == &TokenKind::KwInt {
                        self.advance();
                    }
                    Type::LongLong
                } else {
                    if self.peek() == &TokenKind::KwInt {
                        self.advance();
                    }
                    Type::Long
                }
            }
            TokenKind::KwFloat => {
                self.advance();
                Type::Float
            }
            TokenKind::KwDouble => {
                self.advance();
                if self.peek() == &TokenKind::KwLong {
                    self.advance();
                    Type::LongDouble
                } else {
                    Type::Double
                }
            }
            TokenKind::KwAuto => {
                self.advance();
                Type::Auto
            }
            TokenKind::KwSigned | TokenKind::KwUnsigned => self.parse_signed_type()?,
            _ => unreachable!(),
        };
        Ok(ty)
    }

    fn parse_signed_type(&mut self) -> Result<Type, CompileError> {
        let ty = match self.peek() {
            TokenKind::KwSigned => {
                self.advance();
                if self.peek() == &TokenKind::KwChar {
                    self.advance();
                    Type::SignedChar
                } else if self.peek() == &TokenKind::KwShort {
                    self.advance();
                    Type::Short
                } else if self.peek() == &TokenKind::KwLong {
                    self.advance();
                    if self.peek() == &TokenKind::KwLong {
                        self.advance();
                        Type::LongLong
                    } else {
                        Type::Long
                    }
                } else {
                    if self.peek() == &TokenKind::KwInt {
                        self.advance();
                    }
                    Type::Int
                }
            }
            TokenKind::KwUnsigned => {
                self.advance();
                if self.peek() == &TokenKind::KwChar {
                    self.advance();
                    Type::UnsignedChar
                } else if self.peek() == &TokenKind::KwShort {
                    self.advance();
                    Type::UnsignedShort
                } else if self.peek() == &TokenKind::KwLong {
                    self.advance();
                    if self.peek() == &TokenKind::KwLong {
                        self.advance();
                        Type::UnsignedLongLong
                    } else {
                        Type::UnsignedLong
                    }
                } else {
                    if self.peek() == &TokenKind::KwInt {
                        self.advance();
                    }
                    Type::UnsignedInt
                }
            }
            _ => unreachable!(),
        };
        Ok(ty)
    }
}
