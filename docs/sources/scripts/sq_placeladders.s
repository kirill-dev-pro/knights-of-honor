module sq_placeladders;

int main(CSquad *self, long x, long y, long z)
{
  long res = 0;
  TSL3DPoint pt; pt.x = x; pt.y = y; pt.z = z;
  self->SetUnitsScript("u_march");
  while (res < MSR_ARRIVED)
    res = self->MoveTowardsPt(this, &pt, 200, 200, (long *) 0);
  if (res == MSR_ARRIVED) {
    while (666) {
      self->PlaceLadders(&pt);
      this->Sleep(1000);
    }  
  }
  //while (666)  
  //  this->Sleep(10000);

  return 0;
};