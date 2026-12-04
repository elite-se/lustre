//! The parser's error strategy: what to report when the input does not fit
//! the grammar, and where to resume.
//!
//! It follows ANTLR's default strategy (repair a single missing or surplus
//! token in place; otherwise leave the rule and skip ahead) and differs in two
//! ways:
//!
//! - **It reports facts.** ANTLR's strategy formats a message string. This one
//!   records the kind of error, the token found and the tokens expected, and
//!   leaves the wording to `errors.rs`.
//! - **It resumes only at strong tokens.** ANTLR resumes at any token that may
//!   follow one of the rules being parsed. An identifier or `(` nearly always
//!   qualifies, so the parser would resume in the middle of a broken
//!   statement and report its remains as new errors. This strategy skips to
//!   punctuation or a keyword, such as `;`, `)`, `then` or `tel`.

use std::borrow::Borrow;
use std::ops::Deref;
use std::rc::Rc;

use antlr4rust::atn_simulator::IATNSimulator;
use antlr4rust::char_stream::{CharStream, InputData};
use antlr4rust::error_strategy::ErrorStrategy;
use antlr4rust::errors::{ANTLRError, InputMisMatchError};
use antlr4rust::interval_set::IntervalSet;
use antlr4rust::parser::{Parser, ParserNodeType};
use antlr4rust::rule_context::RuleContext;
use antlr4rust::token::{
    TOKEN_DEFAULT_CHANNEL, TOKEN_EOF, TOKEN_EPSILON, TOKEN_INVALID_TYPE, Token,
};
use antlr4rust::token_factory::TokenFactory;
use antlr4rust::transition::RuleTransition;

use super::errors::{Collector, Kind, is_weak_resume_point};

/// The kinds of state in ANTLR's serialized grammar that matter to `sync`. The
/// numbers are part of ANTLR's serialization format, which every runtime
/// shares; antlr4rust does not export them.
mod state_type {
    pub const BLOCK_START: i32 = 3;
    pub const PLUS_BLOCK_START: i32 = 4;
    pub const STAR_BLOCK_START: i32 = 5;
    pub const STAR_LOOP_BACK: i32 = 9;
    pub const STAR_LOOP_ENTRY: i32 = 10;
    pub const PLUS_LOOP_BACK: i32 = 11;
}

pub(super) struct Strategy<'input, Ctx: ParserNodeType<'input>> {
    errors: Collector,
    /// True from an error until the next token is matched. Further errors in
    /// between are consequences of the first and are not reported.
    recovering: bool,
    /// Where the last recovery started, to detect a recovery that consumed
    /// nothing and would loop forever.
    last_error_index: isize,
    last_error_states: Option<IntervalSet>,
    /// Where the parser stood when `sync` let an unexpected token pass because
    /// the block there may match nothing: the state, the rule context and the
    /// input position. If the same token then fails to match, this is the
    /// place whose expectations describe the error best.
    passed_at: Option<(i32, Rc<Ctx::Type>, isize)>,
}

antlr4rust::tid! { impl<'i, Ctx> TidAble<'i> for Strategy<'i, Ctx> where Ctx: ParserNodeType<'i> }

impl<'input, Ctx: ParserNodeType<'input>> Strategy<'input, Ctx> {
    pub(super) fn new(errors: Collector) -> Self {
        Self {
            errors,
            recovering: false,
            last_error_index: -1,
            last_error_states: None,
            passed_at: None,
        }
    }

    fn end_error_condition(&mut self) {
        self.recovering = false;
        self.last_error_index = -1;
        self.last_error_states = None;
    }

    /// Records one error, unless it is a consequence of the previous one.
    fn report<T, Found>(
        &mut self,
        recognizer: &T,
        kind: Kind,
        found: &Found,
        expected: &IntervalSet,
    ) where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
        Found: Token + ?Sized,
    {
        if self.recovering {
            return;
        }
        self.recovering = true;

        let vocabulary = recognizer.get_vocabulary();
        let expected = std::iter::once(TOKEN_EOF)
            .chain(1..=vocabulary.get_max_token_type())
            .filter(|token_type| expected.contains(*token_type))
            .map(|token_type| vocabulary.get_display_name(token_type).into_owned())
            .collect();
        self.errors
            .parser_error(kind, (found.get_start(), found.get_stop()), expected);
    }

    fn report_current<T>(&mut self, recognizer: &T, kind: Kind)
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        let expected = recognizer.get_expected_tokens();
        let found: &<T::TF as TokenFactory<'input>>::Inner =
            recognizer.get_current_token().borrow();
        self.report(recognizer, kind, found, &expected);
    }

    /// If the token after the current one is what the parser expects, the
    /// current one is surplus: report it and skip it.
    fn single_token_deletion<T>(&mut self, recognizer: &mut T) -> bool
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        let next_token_type = recognizer.get_input_stream_mut().la(2);
        if !recognizer.get_expected_tokens().contains(next_token_type) {
            return false;
        }
        self.report_current(recognizer, Kind::Extraneous);
        recognizer.consume(self);
        self.end_error_condition();
        true
    }

    /// If the current token is what the parser expects after the token it is
    /// looking for, that token is missing: report it and carry on as if it
    /// were there.
    fn single_token_insertion<T>(&mut self, recognizer: &mut T) -> bool
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        let current_token_type = recognizer.get_input_stream_mut().la(1);
        let atn = recognizer.get_interpreter().atn();
        let current_state = atn.states[recognizer.get_state() as usize].as_ref();
        let Some(transition) = current_state.get_transitions().first() else {
            return false;
        };
        let expected_after = atn.next_tokens_in_ctx::<Ctx>(
            atn.states[transition.get_target() as usize].as_ref(),
            Some(recognizer.get_parser_rule_context().deref()),
        );
        if !expected_after.contains(current_token_type) {
            return false;
        }
        self.report_current(recognizer, Kind::Missing);
        true
    }

    /// The token that stands in for a missing one in the parse tree. Its
    /// token index is -1, which is how the lowering code recognises it.
    fn missing_symbol<T>(&self, recognizer: &mut T) -> <T::TF as TokenFactory<'input>>::Tok
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        let expected_type = recognizer
            .get_expected_tokens()
            .get_min()
            .unwrap_or(TOKEN_INVALID_TYPE);
        let text = format!(
            "<missing {}>",
            recognizer.get_vocabulary().get_display_name(expected_type)
        );
        let text = <T::TF as TokenFactory<'input>>::Data::from_text(&text);
        let current: &<T::TF as TokenFactory<'input>>::Inner =
            recognizer.get_current_token().borrow();
        let (line, column) = (current.get_line(), current.get_column());
        recognizer.get_token_factory().create(
            None::<&mut dyn CharStream<<Ctx::TF as TokenFactory<'input>>::From>>,
            expected_type,
            Some(text),
            TOKEN_DEFAULT_CHANNEL,
            -1,
            -1,
            line,
            column,
        )
    }

    /// The tokens at which parsing may resume: whatever can follow one of the
    /// rules that are being parsed, minus the weak resume points.
    fn recovery_set<T>(&self, recognizer: &T) -> IntervalSet
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        let atn = recognizer.get_interpreter().atn();
        let mut follow = IntervalSet::new();
        let mut ctx = Some(recognizer.get_parser_rule_context().clone());
        while let Some(current) = ctx {
            let Ok(invoking_state) = usize::try_from(current.get_invoking_state()) else {
                break;
            };
            let transition = atn.states[invoking_state]
                .get_transitions()
                .first()
                .expect("a rule is invoked through a transition")
                .cast::<RuleTransition>();
            follow.add_set(atn.next_tokens(atn.states[transition.follow_state as usize].as_ref()));
            ctx = current.get_parent_ctx();
        }

        let vocabulary = recognizer.get_vocabulary();
        let mut strong = IntervalSet::new();
        for token_type in std::iter::once(TOKEN_EOF).chain(1..=vocabulary.get_max_token_type()) {
            if follow.contains(token_type)
                && !is_weak_resume_point(&vocabulary.get_display_name(token_type))
            {
                strong.add_one(token_type);
            }
        }
        strong
    }

    fn consume_until<T>(&mut self, recognizer: &mut T, set: &IntervalSet)
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        let mut token_type = recognizer.get_input_stream_mut().la(1);
        while token_type != TOKEN_EOF && !set.contains(token_type) {
            recognizer.consume(self);
            token_type = recognizer.get_input_stream_mut().la(1);
        }
    }

    /// Skips the rest of a broken construct: up to a token of `resume_at`, or
    /// past the next `;`.
    ///
    /// Every declaration and statement ends with `;`. If no rule being parsed
    /// is waiting for one, the `;` closes the construct that failed, and
    /// whatever comes after it is a fresh start.
    fn skip_broken_construct<T>(&mut self, recognizer: &mut T, resume_at: &IntervalSet)
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        loop {
            let token_type = recognizer.get_input_stream_mut().la(1);
            if token_type == TOKEN_EOF || resume_at.contains(token_type) {
                return;
            }
            let closes_construct = self.display_name(recognizer, token_type) == "';'";
            recognizer.consume(self);
            if closes_construct {
                return;
            }
        }
    }

    fn display_name<T>(&self, recognizer: &T, token_type: i32) -> String
    where
        T: Parser<'input, Node = Ctx, TF = Ctx::TF>,
    {
        recognizer
            .get_vocabulary()
            .get_display_name(token_type)
            .into_owned()
    }
}

impl<'a, T: Parser<'a>> ErrorStrategy<'a, T> for Strategy<'a, T::Node> {
    fn reset(&mut self, _recognizer: &mut T) {
        self.end_error_condition();
    }

    /// Called when a single expected token does not match.
    fn recover_inline(
        &mut self,
        recognizer: &mut T,
    ) -> Result<<T::TF as TokenFactory<'a>>::Tok, ANTLRError> {
        if self.single_token_deletion(recognizer) {
            // The surplus token is gone; the one behind it is the match.
            let matched = recognizer.get_current_token().clone();
            recognizer.consume(self);
            return Ok(matched);
        }
        if self.single_token_insertion(recognizer) {
            return Ok(self.missing_symbol(recognizer));
        }
        // Only if no token was consumed since: otherwise the remembered place
        // lies behind the parser and its expectations are stale.
        let index = recognizer.get_input_stream_mut().index();
        Err(ANTLRError::InputMismatchError(
            match self.passed_at.take() {
                Some((state, ctx, at)) if at == index => {
                    InputMisMatchError::with_state(recognizer, state, ctx)
                }
                _ => InputMisMatchError::new(recognizer),
            },
        ))
    }

    /// Called after `report_error`, to skip the input that belongs to the
    /// broken construct.
    fn recover(&mut self, recognizer: &mut T, _e: &ANTLRError) -> Result<(), ANTLRError> {
        let index = recognizer.get_input_stream_mut().index();
        let state = recognizer.get_state();
        // The same error at the same place again: the last recovery consumed
        // nothing. Skip one token so that parsing cannot loop.
        if self.last_error_index == index
            && self
                .last_error_states
                .as_ref()
                .is_some_and(|states| states.contains(state))
        {
            recognizer.consume(self);
        }
        self.last_error_index = recognizer.get_input_stream_mut().index();
        self.last_error_states
            .get_or_insert_with(IntervalSet::new)
            .add_one(state);

        let resume_at = self.recovery_set(recognizer);
        self.skip_broken_construct(recognizer, &resume_at);
        Ok(())
    }

    /// Called before the parser chooses between the alternatives of a block or
    /// decides whether to run a loop again. An unexpected token is handled
    /// here, where the parser still knows what it expected.
    fn sync(&mut self, recognizer: &mut T) -> Result<(), ANTLRError> {
        if self.recovering {
            return Ok(());
        }
        let next = recognizer.get_input_stream_mut().la(1);
        let state_number = recognizer.get_state();
        let atn = recognizer.get_interpreter().atn();
        let state = atn.states[state_number as usize].as_ref();
        let next_tokens = atn.next_tokens(state);

        if next_tokens.contains(next) {
            self.passed_at = None;
            return Ok(());
        }
        if next_tokens.contains(TOKEN_EPSILON) {
            // The block may match nothing; remember where the parser stood in
            // case the token turns out to be wrong for what follows too.
            let index = recognizer.get_input_stream_mut().index();
            if !matches!(self.passed_at, Some((_, _, at)) if at == index) {
                let ctx = recognizer.get_parser_rule_context().clone();
                self.passed_at = Some((state_number, ctx, index));
            }
            return Ok(());
        }

        match state.get_state_type_id() {
            state_type::BLOCK_START
            | state_type::PLUS_BLOCK_START
            | state_type::STAR_BLOCK_START
            | state_type::STAR_LOOP_ENTRY => {
                // ANTLR would drop the token whenever the one behind it fits.
                // For punctuation and keywords that is nearly always wrong:
                // in `if then 1 else 2` it would drop `then` and read `1` as
                // the condition. Something is missing before such a token;
                // the token itself is right.
                let surplus = is_weak_resume_point(&self.display_name(recognizer, next))
                    && self.single_token_deletion(recognizer);
                if !surplus {
                    return Err(ANTLRError::InputMismatchError(InputMisMatchError::new(
                        recognizer,
                    )));
                }
            }
            state_type::PLUS_LOOP_BACK | state_type::STAR_LOOP_BACK => {
                self.report_current(recognizer, Kind::Extraneous);
                let mut resume_at = recognizer.get_expected_tokens();
                resume_at.add_set(&self.recovery_set(recognizer));
                self.consume_until(recognizer, &resume_at);
            }
            _ => {}
        }
        Ok(())
    }

    fn in_error_recovery_mode(&mut self, _recognizer: &mut T) -> bool {
        self.recovering
    }

    /// Called when a rule fails as a whole.
    fn report_error(&mut self, recognizer: &mut T, e: &ANTLRError) {
        match e {
            ANTLRError::InputMismatchError(error) => {
                let expected = error.base.get_expected_tokens(recognizer);
                self.report(
                    recognizer,
                    Kind::Mismatched,
                    &error.base.offending_token,
                    &expected,
                );
            }
            // No alternative fits. If the lookahead failed on its very first
            // token, the parser's state says what could have stood there. If
            // it failed later, the state describes the wrong place.
            ANTLRError::NoAltError(error) => {
                let found = &error.base.offending_token;
                if found.get_token_index() == error.start_token.get_token_index() {
                    let expected = error.base.get_expected_tokens(recognizer);
                    self.report(recognizer, Kind::Mismatched, found, &expected);
                } else {
                    self.report(recognizer, Kind::NoAlternative, found, &IntervalSet::new());
                }
            }
            _ => self.report_current(recognizer, Kind::NoAlternative),
        }
    }

    fn report_match(&mut self, _recognizer: &mut T) {
        self.end_error_condition();
    }
}
