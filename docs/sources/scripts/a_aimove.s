module a_aimove;

int a_march::main(CArmy *pArmy, long x, long y);
void a_land::main(CArmy *pArmy, long x, long y);
int a_board::main(CArmy *pArmy, long h);

void main(CArmy* pArmy, long x, long y)
{
  // Journey through seas and lands:   :)
  long res = 0;
  TSL3DPoint pt;

  while (TRUE)
  {
    pt.x = x; pt.y = y;

    // See what the army needs to do next:
    switch (SAIGetNextRoutePart(pArmy, &pt))
    {
    case 0: break;
    case 1: // Enter an adjacent realm (land -> land)
      //a_march::main(pArmy, pt.x, pt.y);
      {
        //long res = 0;
        //while (res < MSR_ARRIVED)
          res = pArmy->MoveTowardsPt(this, &pt, 0, 2000, (long *) 0);
      }

    case 2: // Board a ship in an adjacent sea (land -> sea)
      a_board::main(pArmy, pt.x);

    case 3: // Land into an adjacent realm (sea -> land)
      a_land::main(pArmy, pt.x, pt.y);
    }       

    this->Sleep(1000);
  }

  // Now the army should be in the target realm, so just move to the target point:
  a_march::main(pArmy, x, y);

};