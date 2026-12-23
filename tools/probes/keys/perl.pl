use strict;
use warnings;

my @rows = (['B', '05'], ['A', '5'], ['C', '2'], ['D', '2']);
my $calls = '';
sub score {
    $calls .= $_[0][0];
    return int($_[0][1]);
}

sub check {
    my ($name, $order) = @_;
    $calls = '';
    my $ids = join '', map { $_->[0] } $order->(@rows);
    print "$name $ids $calls\n";
    die "unstable order" unless $ids eq 'CDBA';
}

check('comparison', sub { sort { score($a) <=> score($b) } @_ });
check('cached', sub {
    map  { $_->[1] }
    sort { $a->[0] <=> $b->[0] }
    map  { [score($_), $_] } @_;
});
die "key order" unless $calls eq 'BACD';
