use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use custom_string::ValidationError;
use lex::lexer::Span;
use proto_packet_parse::{ReservedItemTree, ReservedTree};
use proto_packet_tree::{Reserved, TreeError};
use std::num::NonZeroU16;

impl SchemaFileValidator<'_> {
    //! Reserved

    /// Validates the reserved statements of a type whose members have names of the type `N`.
    ///
    /// # Note
    /// - A duplicate also points at the first item it shares a tag number or a name with.
    /// - The errors of every item are returned.
    pub(crate) fn validate_reserved<N>(
        &self,
        trees: &[ReservedTree],
    ) -> Result<Reserved, Vec<ValidateError>>
    where
        for<'a> N: TryFrom<&'a str, Error = ValidationError>,
    {
        let mut reserved: Reserved = Reserved::default();
        let mut errors: Vec<ValidateError> = Vec::default();
        let items: Vec<ReservedItemTree> = trees
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter().copied())
            .collect();
        for (index, item) in items.iter().enumerate() {
            let result: Result<(), ValidateError> = match *item {
                ReservedItemTree::Name(span) => {
                    self.validate_reserved_name::<N>(span, &items[..index], &mut reserved)
                }
                _ => self.validate_reserved_tags(item, &items[..index], &mut reserved),
            };
            if let Err(error) = result {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            Ok(reserved)
        } else {
            Err(errors)
        }
    }

    /// Validates the name at the `span` & adds it to the `reserved` items after the `earlier`.
    fn validate_reserved_name<N>(
        &self,
        span: Span,
        earlier: &[ReservedItemTree],
        reserved: &mut Reserved,
    ) -> Result<(), ValidateError>
    where
        for<'a> N: TryFrom<&'a str, Error = ValidationError>,
    {
        self.validate_name::<N>(span)?;
        let name: &str = span.text(self.source());
        reserved
            .add_name(name.to_string())
            .map_err(|error: TreeError| {
                let first: Option<Span> = earlier
                    .iter()
                    .map(ReservedItemTree::span)
                    .find(|earlier: &Span| earlier.text(self.source()) == name);
                ValidateError::new(span, ValidateErrorReason::Tree(error)).with_first(first)
            })
    }

    /// Validates the tag numbers of the `item` & adds them to the `reserved` after the `earlier`.
    fn validate_reserved_tags(
        &self,
        item: &ReservedItemTree,
        earlier: &[ReservedItemTree],
        reserved: &mut Reserved,
    ) -> Result<(), ValidateError> {
        let (start, end): (NonZeroU16, NonZeroU16) = match *item {
            ReservedItemTree::Range { start, end } => (
                self.validate_tag_number(start)?,
                self.validate_tag_number(end)?,
            ),
            _ => {
                let tag: NonZeroU16 = self.validate_tag_number(item.span())?;
                (tag, tag)
            }
        };
        reserved.add_tags(start, end).map_err(|error: TreeError| {
            let first: Option<Span> = match error {
                TreeError::DuplicateReserved { .. } => self.reserving_item(earlier, start, end),
                _ => None,
            };
            ValidateError::new(item.span(), ValidateErrorReason::Tree(error)).with_first(first)
        })
    }

    /// Gets the span of the first of the `items` that reserves a tag from the `start` to the `end`.
    fn reserving_item<'a, I>(&self, items: I, start: NonZeroU16, end: NonZeroU16) -> Option<Span>
    where
        I: IntoIterator<Item = &'a ReservedItemTree>,
    {
        items
            .into_iter()
            .find(|item: &&ReservedItemTree| {
                self.reserved_tags(item)
                    .is_some_and(|(first, last)| first <= end && start <= last)
            })
            .map(|item: &ReservedItemTree| item.span())
    }

    /// Gets the first & the last tag number of the `item`.
    ///
    /// # Note
    /// - A name or an invalid tag number has none.
    fn reserved_tags(&self, item: &ReservedItemTree) -> Option<(NonZeroU16, NonZeroU16)> {
        match *item {
            ReservedItemTree::Tag(tag) => {
                let tag: NonZeroU16 = self.validate_tag_number(tag).ok()?;
                Some((tag, tag))
            }
            ReservedItemTree::Range { start, end } => Some((
                self.validate_tag_number(start).ok()?,
                self.validate_tag_number(end).ok()?,
            )),
            ReservedItemTree::Name(_) => None,
        }
    }

    /// Creates the error of the tree `error` of a member at the `span` with a reserved item.
    ///
    /// # Note
    /// - The error also points at the item of the reserved `trees` that reserves it.
    pub(crate) fn reserved_error(
        &self,
        error: TreeError,
        span: Span,
        trees: &[ReservedTree],
    ) -> ValidateError {
        let items: Vec<&ReservedItemTree> = trees
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter())
            .collect();
        let first: Option<Span> = match &error {
            TreeError::ReservedTagNumber { tag_number, .. } => {
                self.reserving_item(items, *tag_number, *tag_number)
            }
            TreeError::ReservedName { name, .. } => items
                .into_iter()
                .find(|item: &&ReservedItemTree| {
                    matches!(item, ReservedItemTree::Name(span) if span.text(self.source()) == name)
                })
                .map(|item: &ReservedItemTree| item.span()),
            _ => None,
        };
        ValidateError::new(span, ValidateErrorReason::Tree(error)).with_first(first)
    }
}
