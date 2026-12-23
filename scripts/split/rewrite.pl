#!/usr/bin/env perl
# scripts/split/rewrite.pl <crate_ident> <map>... -- <file>...
#
# The path rewrite of `move.sh`: every `old => new` line of the maps, where `old` is `crate::<m>`
# or `alpheus_daemon::<m>`, rewrites that path in the files, written out (`crate::log::write`) or
# inside a grouped import (`use crate::{log, sys}` loses `log`, and gains `use alpheus_base::log;`).
# A `crate::` line is skipped in the crate it points to (its own code keeps `crate::`) and in a
# `tests/` folder, where `crate::` is only text inside a fixture. In a split crate's own `src/`,
# `<crate_ident>::` becomes `crate::` (a file an earlier move rewrote has come in); never in the
# daemon, whose `main.rs` names its library `alpheus_daemon::`.
use strict;
use warnings;

my $self = shift @ARGV;
my (@maps, @files);
my $seen_sep = 0;
for (@ARGV) { if ($_ eq '--') { $seen_sep = 1 } elsif ($seen_sep) { push @files, $_ } else { push @maps, $_ } }

my @rules;
for my $map (@maps) {
    open my $fh, '<', $map or die "$map: $!";
    while (<$fh>) {
        next unless /^\s*(\S+)\s*=>\s*(\S+)\s*$/;
        push @rules, [$1, $2];
    }
}

# Splits the inside of `{...}` at its top-level commas.
sub items {
    my ($body) = @_;
    my ($depth, $cur, @out) = (0, '');
    for my $c (split //, $body) {
        $depth++ if $c eq '{';
        $depth-- if $c eq '}';
        if ($c eq ',' && $depth == 0) { push @out, $cur; $cur = '' } else { $cur .= $c }
    }
    push @out, $cur;
    return grep { /\S/ } map { s/^\s+|\s+$//gr } @out;
}

# `vis use prefix::{...};` without the items under `module`, and a `use new...;` line for each.
sub regroup {
    my ($vis, $body, $prefix, $module, $new) = @_;
    my (@keep, @lines);
    for my $item (items($body)) {
        if ($item =~ /^\Q$module\E(?=::|\s+as\s|$)(.*)$/s) { push @lines, "${vis}use $new$1;" } else { push @keep, $item }
    }
    return undef unless @lines;
    return join("\n", @lines) . (@keep ? "\n${vis}use ${prefix}::{" . join(', ', @keep) . "};" : '');
}

sub apply {
    my ($text, $old, $new) = @_;
    my ($prefix, $module) = $old =~ /^(crate|alpheus_daemon)::(.+)$/ or die "rule $old: not crate:: nor alpheus_daemon::";
    $text =~ s{((?:pub(?:\([a-z]+\))?\s+)?)use\s+\Q$prefix\E::\{(?<body>(?:[^{}]++|\{(?&body)\})*)\};}{
        regroup($1, $+{body}, $prefix, $module, $new) // $&
    }ge;
    $text =~ s{(?<![\$\w])\Q$old\E(?!\w)}{$new}g;
    return $text;
}

for my $file (@files) {
    open my $fh, '<', $file or die "$file: $!";
    my $text = do { local $/; <$fh> };
    close $fh;
    my $orig = $text;
    # A path an earlier move wrote to this crate, in a file that has now come into it, is `crate::` again.
    $text =~ s{(?<![\$\w])\Q$self\E::}{crate::}g if $self ne "alpheus_daemon" && $file =~ m{(^|/)crates/[^/]+/src/};
    for my $r (@rules) {
        my ($old, $new) = @$r;
        next if $old =~ /^crate::/ && ($new =~ /^\Q$self\E::/ || $file =~ m{(^|/)crates/[^/]+/tests/});
        $text = apply($text, $old, $new);
    }
    next if $text eq $orig;
    open my $out, '>', $file or die "$file: $!";
    print $out $text;
}
