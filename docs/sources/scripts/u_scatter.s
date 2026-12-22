module u_scatter;

int unit::MoveToXY(CUnit *pu, long x, long y, long nDist);

int main(CUnit *pu, long x, long y)
{
  unit::MoveToXY(pu, x, y, 0);
  DestroyMOPuff(pu);
  return 0;
};