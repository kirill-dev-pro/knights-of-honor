module unit_walk;

int unit::MoveToXY(CUnit *pu, long x, long y, long nDist);

int main(CUnit *pu, long lDestX, long lDestY, short lDestLevel)
{
  TSL3DPoint pt; 
  //long x; pu->GetGPos(&x, &lDestY);
  pt.x = lDestX; pt.y = lDestY; pt.z = lDestLevel;
  return unit::MoveToPt(pu, &pt, 0);
};